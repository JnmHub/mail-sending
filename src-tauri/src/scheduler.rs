//! 多 worker 群发循环（规范 §17.3）。
//!
//! 多个 worker 并发：挑一个 running campaign → 原子领取一个到期 job → 挑可用账号 →
//! 换票 → SMTP → 按结果落库 → 等 `gap_seconds`。账号用进程内租约避免同时使用，
//! job 用数据库事务原子领取；暂停/终止仍只改数据库状态。

use crate::{
    api::AppState,
    coupons,
    db::{self, CampaignDto, JobDto, SenderDto},
    oauth,
    smtp::{self, SendFailure, SendOutcome},
    sub2api,
    templates,
    tokens::TokenError,
};
use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

const MAX_WORKERS: usize = 20;
const DEFAULT_CONCURRENCY: usize = 4;

pub fn spawn(state: AppState) {
    let desired = Arc::new(AtomicUsize::new(read_concurrency(&state)));

    // 配置与维护任务：定期读取并发设置，改动无需重启。
    {
        let state = state.clone();
        let desired = desired.clone();
        tokio::spawn(async move {
            let mut last_maintenance = Instant::now();
            loop {
                if let Ok(Some(value)) = state.db.meta_get("scheduler_concurrency") {
                    if let Ok(count) = value.parse::<usize>() {
                        let next = count.clamp(1, MAX_WORKERS);
                        let previous = desired.swap(next, Ordering::Relaxed);
                        if previous != next {
                            tracing::info!("发送并发调整为 {next}");
                        }
                    }
                }
                if last_maintenance.elapsed() >= Duration::from_secs(60) {
                    if let Err(err) = state.db.maintenance() {
                        tracing::warn!("worker 维护失败: {err}");
                    }
                    last_maintenance = Instant::now();
                }
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        });
    }

    for index in 0..MAX_WORKERS {
        let state = state.clone();
        let desired = desired.clone();
        tokio::spawn(async move {
            worker_loop(state, index, desired).await;
        });
    }
    tracing::info!(
        "群发 worker 已启动，当前并发 {}，上限 {MAX_WORKERS}",
        desired.load(Ordering::Relaxed)
    );
}

fn read_concurrency(state: &AppState) -> usize {
    state
        .db
        .meta_get("scheduler_concurrency")
        .ok()
        .flatten()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(DEFAULT_CONCURRENCY)
        .clamp(1, MAX_WORKERS)
}

async fn worker_loop(state: AppState, index: usize, desired: Arc<AtomicUsize>) {
    loop {
        if index >= desired.load(Ordering::Relaxed) {
            tokio::time::sleep(Duration::from_secs(2)).await;
            continue;
        }
        let campaign = match state.db.pick_running_campaign() {
            Ok(Some(campaign)) => campaign,
            Ok(None) => {
                tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            }
            Err(err) => {
                tracing::error!("读取 running campaign 失败: {err}");
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
        };
        match tick(&state, &campaign).await {
            Ok(wait) => tokio::time::sleep(wait).await,
            Err(err) => {
                tracing::error!("campaign {} tick 失败: {err:#}", campaign.id);
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }
}

async fn tick(state: &AppState, campaign: &CampaignDto) -> anyhow::Result<Duration> {
    let now = db::now();
    let Some(mut job) = state.db.claim_next_job(campaign.id, now)? else {
        state.db.finish_campaign_if_idle(campaign.id)?;
        return Ok(Duration::from_secs(2));
    };

    let Some((sender, _lease)) = choose_sender(state, campaign, &job, db::now())? else {
        state.db.job_requeue(job.id, "")?;
        tracing::warn!(
            "campaign {} 没有可用账号（配额/冷却/间隔/正在发送），30 秒后重试",
            campaign.id
        );
        return Ok(Duration::from_secs(30));
    };

    if let Err(detail) = ensure_coupon(state, &mut job).await {
        let attempts = job.coupon_attempts + 1;
        if attempts >= 3 {
            state.db.job_coupon_failed(job.id, &detail)?;
            state.db.record_recipient_failed(job.recipient_id, &detail)?;
            state.db.increment_campaign_failed(campaign.id)?;
            let _ = state.db.insert_event(
                Some(job.id),
                Some(sender.id),
                "error",
                "coupon_failed",
                &detail,
            );
            tracing::error!("job {} 优惠券创建失败，已停止发送: {detail}", job.id);
            return Ok(Duration::from_secs(2));
        }
        let backoff = 60.0 * attempts as f64;
        state.db
            .job_coupon_retry(job.id, db::now() + backoff, &detail)?;
        let _ = state.db.insert_event(
            Some(job.id),
            Some(sender.id),
            "warn",
            "coupon_retry",
            &detail,
        );
        tracing::warn!("job {} 优惠券创建失败，第 {attempts} 次重试: {detail}", job.id);
        return Ok(Duration::from_secs(5));
    }

    let (attachments, inline_images) = match load_attachments(state, campaign.id) {
        Ok(items) => items,
        Err(detail) => {
            state.db.job_failed(job.id, &detail)?;
            state.db.record_recipient_failed(job.recipient_id, &detail)?;
            state.db.increment_campaign_failed(campaign.id)?;
            let _ = state.db.insert_event(
                Some(job.id),
                Some(sender.id),
                "error",
                "attachment_failed",
                &detail,
            );
            tracing::error!("job {} 附件读取失败，已停止发送: {detail}", job.id);
            return Ok(Duration::from_secs(2));
        }
    };

    state.db.set_job_sending(job.id, sender.id)?;

    let token = match state
        .tokens
        .get(&state.http, &state.db, sender.id, oauth::SCOPE_SMTP)
        .await
    {
        Ok(token) => token,
        Err(TokenError::OAuth(err)) => {
            let code = err.code().unwrap_or("network_error").to_string();
            let detail = err.detail();
            let target = match code.as_str() {
                "invalid_grant" => Some("dead"),
                "interaction_required" => Some("blocked"),
                _ => None,
            };
            state.db.record_verify_err(sender.id, target, &detail)?;
            state.db.job_requeue(job.id, &detail)?;
            let _ = state.db.insert_event(
                Some(job.id),
                Some(sender.id),
                "error",
                "auth_failed",
                &detail,
            );
            return Ok(Duration::from_secs(2));
        }
        Err(err) => {
            let detail = err.to_string();
            state.db.job_requeue(job.id, &detail)?;
            let _ = state.db.insert_event(
                Some(job.id),
                Some(sender.id),
                "error",
                "sender_unavailable",
                &detail,
            );
            return Ok(Duration::from_secs(5));
        }
    };

    let outcome = deliver(&job, &sender, &token, &attachments, &inline_images).await;

    match outcome {
        SendOutcome::Sent { message_id, .. } => {
            mark_sent(state, campaign, &job, &sender, &message_id)?;
            Ok(post_send_wait(state, campaign))
        }
        SendOutcome::Failed(SendFailure::Auth(detail)) => {
            // 换一次票再试；仍失败说明授权已废。
            state.tokens.invalidate(sender.id);
            match state
                .tokens
                .get(&state.http, &state.db, sender.id, oauth::SCOPE_SMTP)
                .await
            {
                Ok(token) => match deliver(&job, &sender, &token, &attachments, &inline_images).await {
                    SendOutcome::Sent { message_id, .. } => {
                        mark_sent(state, campaign, &job, &sender, &message_id)?;
                        Ok(post_send_wait(state, campaign))
                    }
                    SendOutcome::Failed(failure) => {
                        finish_failure(state, campaign, &job, &sender, failure)
                    }
                },
                Err(err) => {
                    let detail = format!("{detail}; 重换票失败: {err}");
                    state.db.record_send_dead(sender.id, &detail)?;
                    state.db.job_requeue(job.id, &detail)?;
                    state.db.insert_event(
                        Some(job.id),
                        Some(sender.id),
                        "error",
                        "auth_failed",
                        &detail,
                    )?;
                    Ok(Duration::from_secs(2))
                }
            }
        }
        SendOutcome::Failed(failure) => {
            finish_failure(state, campaign, &job, &sender, failure)
        }
    }
}

fn post_send_wait(state: &AppState, campaign: &CampaignDto) -> Duration {
    let sent = state
        .db
        .campaign(campaign.id)
        .ok()
        .flatten()
        .map(|item| item.sent)
        .unwrap_or(campaign.sent + 1);
    if campaign.batch_size > 0
        && campaign.batch_interval > 0.0
        && sent > 0
        && sent % campaign.batch_size == 0
    {
        Duration::from_secs_f64(campaign.batch_interval)
    } else {
        Duration::from_secs_f64(campaign.gap_seconds.max(0.5))
    }
}

fn mark_sent(
    state: &AppState,
    campaign: &CampaignDto,
    job: &JobDto,
    sender: &SenderDto,
    message_id: &str,
) -> anyhow::Result<()> {
    let at = db::now();
    state.db.record_send_ok(sender.id, at)?;
    state.db.job_sent(job.id, message_id, at)?;
    state.db.record_recipient_sent(job.recipient_id, at)?;
    state.db.increment_campaign_sent(campaign.id)?;
    state.db.insert_event(
        Some(job.id),
        Some(sender.id),
        "info",
        "sent",
        &format!("to={} message_id={message_id}", job.to_email),
    )?;
    Ok(())
}

fn finish_failure(
    state: &AppState,
    campaign: &CampaignDto,
    job: &JobDto,
    sender: &SenderDto,
    failure: SendFailure,
) -> anyhow::Result<Duration> {
    let detail = failure.detail().to_string();
    match failure {
        SendFailure::Throttled(_) => {
            state
                .db
                .record_send_throttled(sender.id, db::now(), &detail)?;
            state.db.job_requeue(job.id, &detail)?;
            state.db.insert_event(
                Some(job.id),
                Some(sender.id),
                "warn",
                "throttled",
                &detail,
            )?;
            Ok(Duration::from_secs(2))
        }
        SendFailure::Auth(_) => {
            state.db.record_send_dead(sender.id, &detail)?;
            state.db.job_requeue(job.id, &detail)?;
            state.db.insert_event(
                Some(job.id),
                Some(sender.id),
                "error",
                "auth_failed",
                &detail,
            )?;
            Ok(Duration::from_secs(2))
        }
        SendFailure::Rejected(_) => {
            state.db.record_send_fail(sender.id, &detail)?;
            state.db.job_failed(job.id, &detail)?;
            state.db.record_recipient_failed(job.recipient_id, &detail)?;
            state.db.increment_campaign_failed(campaign.id)?;
            state.db.insert_event(
                Some(job.id),
                Some(sender.id),
                "error",
                "failed",
                &detail,
            )?;
            Ok(Duration::from_secs(1))
        }
        SendFailure::Retryable(_) => {
            state.db.record_send_fail(sender.id, &detail)?;
            if job.attempts + 1 >= 3 {
                state.db.job_failed(job.id, &detail)?;
                state.db.record_recipient_failed(job.recipient_id, &detail)?;
                state.db.increment_campaign_failed(campaign.id)?;
                state.db.insert_event(
                    Some(job.id),
                    Some(sender.id),
                    "error",
                    "failed",
                    &detail,
                )?;
            } else {
                state.db.job_retry(
                    job.id,
                    db::now() + 60.0 * (job.attempts + 1) as f64,
                    &detail,
                )?;
                state.db.insert_event(
                    Some(job.id),
                    Some(sender.id),
                    "warn",
                    "retried",
                    &detail,
                )?;
            }
            Ok(Duration::from_secs(1))
        }
        SendFailure::Invalid(_) => {
            state.db.job_failed(job.id, &detail)?;
            state.db.record_recipient_failed(job.recipient_id, &detail)?;
            state.db.increment_campaign_failed(campaign.id)?;
            state.db.insert_event(
                Some(job.id),
                Some(sender.id),
                "error",
                "failed",
                &detail,
            )?;
            Ok(Duration::from_secs(1))
        }
    }
}

async fn ensure_coupon(state: &AppState, job: &mut JobDto) -> Result<(), String> {
    if job.coupon_rule_id <= 0 {
        return Ok(());
    }
    if job.coupon_code.is_empty() {
        let base_url = state
            .db
            .meta_get("sub2api_base_url")
            .map_err(|err| err.to_string())?
            .unwrap_or_default();
        let api_key = state
            .db
            .meta_get("sub2api_admin_key")
            .map_err(|err| err.to_string())?
            .unwrap_or_default();
        if base_url.is_empty() || api_key.is_empty() {
            return Err("优惠券规则已启用，但 sub2api 未配置".to_string());
        }
        let expires_at = if job.coupon_expires_in_days > 0 {
            db::now() + job.coupon_expires_in_days as f64 * 86_400.0
        } else {
            job.coupon_expires_at
        };
        let generated = sub2api::generate_redeem_code(
            &state.http,
            &base_url,
            &api_key,
            &format!("mailer-job-{}", job.id),
            &job.coupon_type,
            job.coupon_value,
            job.coupon_validity_days,
            job.coupon_group_id,
            expires_at,
        )
        .await?;
        let expires_at = if generated.expires_at > 0.0 {
            generated.expires_at
        } else {
            expires_at
        };
        state
            .db
            .set_job_coupon_created(job.id, &generated.code, expires_at)
            .map_err(|err| err.to_string())?;
        job.coupon_code = generated.code;
        job.coupon_expires_at = expires_at;
        job.coupon_status = "created".to_string();
        job.coupon_error.clear();
    }
    let expires = coupons::format_expiry(job.coupon_expires_at);
    let subject = templates::apply_coupon(&job.subject, &job.coupon_code, &expires);
    let body = templates::apply_coupon(&job.body, &job.coupon_code, &expires);
    if subject != job.subject || body != job.body {
        state
            .db
            .update_job_rendered(job.id, &subject, &body)
            .map_err(|err| err.to_string())?;
        job.subject = subject;
        job.body = body;
    }
    Ok(())
}

fn load_attachments(
    state: &AppState,
    campaign_id: i64,
) -> Result<(Vec<smtp::OutgoingAttachment>, Vec<smtp::OutgoingInlineImage>), String> {
    let records = state
        .db
        .campaign_attachments(campaign_id)
        .map_err(|err| err.to_string())?;
    let mut attachments = Vec::new();
    let mut inline_images = Vec::new();
    for record in records {
        let data = std::fs::read(&record.path)
            .map_err(|err| format!("读取附件「{}」失败：{err}", record.filename))?;
        if record.inline {
            inline_images.push(smtp::OutgoingInlineImage {
                cid: record.cid,
                filename: record.filename,
                mime: record.mime,
                data,
            });
        } else {
            attachments.push(smtp::OutgoingAttachment {
                filename: record.filename,
                mime: record.mime,
                data,
            });
        }
    }
    Ok((attachments, inline_images))
}

async fn deliver(
    job: &JobDto,
    sender: &SenderDto,
    token: &str,
    attachments: &[smtp::OutgoingAttachment],
    inline_images: &[smtp::OutgoingInlineImage],
) -> SendOutcome {
    let (text, html) = if job.format == "html" {
        (templates::html_to_text(&job.body), Some(job.body.clone()))
    } else {
        (job.body.clone(), None)
    };
    let outgoing = smtp::Outgoing {
        from_email: sender.email.clone(),
        from_name: job.from_name.clone(),
        to: job.to_email.clone(),
        subject: job.subject.clone(),
        text,
        html,
    };
    let token = token.to_string();
    let attachments = attachments.to_vec();
    let inline_images = inline_images.to_vec();
    match tokio::task::spawn_blocking(move || {
        smtp::send(&outgoing, &attachments, &inline_images, &token)
    })
    .await {
        Ok(outcome) => outcome,
        Err(err) => SendOutcome::Failed(SendFailure::Retryable(format!(
            "发送线程异常: {err}"
        ))),
    }
}

struct SenderLease {
    id: i64,
    busy: Arc<Mutex<HashSet<i64>>>,
}

impl Drop for SenderLease {
    fn drop(&mut self) {
        if let Ok(mut busy) = self.busy.lock() {
            busy.remove(&self.id);
        }
    }
}

fn choose_sender(
    state: &AppState,
    campaign: &CampaignDto,
    job: &JobDto,
    now: f64,
) -> anyhow::Result<Option<(SenderDto, SenderLease)>> {
    let mut ids = vec![job.sender_id];
    for id in &campaign.sender_ids {
        if *id != job.sender_id {
            ids.push(*id);
        }
    }

    let busy = state.sender_busy.clone();
    let mut busy = busy.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    for id in ids {
        if busy.contains(&id) {
            continue;
        }
        let Some(sender) = state.db.sender(id)? else {
            continue;
        };
        if !sender.enabled
            || matches!(sender.state.as_str(), "dead" | "blocked" | "throttled")
            || sender.cooldown_remaining > 0
            || sender.sent_today >= sender.day_quota
        {
            continue;
        }
        if state
            .db
            .sent_count_for_sender(campaign.id, sender.id)?
            >= campaign.per_sender_cap
        {
            continue;
        }
        if sender.last_sent_at > 0.0 && now - sender.last_sent_at < campaign.gap_seconds {
            continue;
        }
        busy.insert(sender.id);
        return Ok(Some((
            sender,
            SenderLease {
                id: id,
                busy: state.sender_busy.clone(),
            },
        )));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let db = db::Db::new(dir.path().join("test.db"));
        db.init().unwrap();
        let conn = db.open().unwrap();
        conn.execute(
            "INSERT INTO senders (email, client_id, refresh_token, state, day_quota, sent_today, last_sent_at, created_at)
             VALUES ('a@hotmail.com', 'c', 't', 'ready', 4, 4, 0, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO senders (email, client_id, refresh_token, state, day_quota, sent_today, last_sent_at, created_at)
             VALUES ('b@hotmail.com', 'c', 't', 'ready', 4, 0, 0, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO recipients (email, created_at) VALUES ('r@example.com', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO templates (name, display_name, format, subject, body, created_at, updated_at)
             VALUES ('t', 'n', 'text', 's', 'b', 1, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO campaigns (name, template_id, sender_ids, per_sender_cap, gap_seconds, created_at)
             VALUES ('c', 1, '[1,2]', 2, 3.0, 1)",
            [],
        )
        .unwrap();
        drop(conn);
        (dir, AppState::new(db))
    }

    fn job(sender_id: i64) -> JobDto {
        JobDto {
            id: 1,
            campaign_id: 1,
            sender_id,
            sender_email: String::new(),
            to_email: "r@example.com".into(),
            subject: "s".into(),
            body: "b".into(),
            from_name: "n".into(),
            format: "text".into(),
            status: "queued".into(),
            attempts: 0,
            message_id: String::new(),
            error: String::new(),
            scheduled_at: 0.0,
            sent_at: 0.0,
            recipient_id: 1,
            imap_verified: false,
            coupon_rule_id: 0,
            coupon_type: String::new(),
            coupon_value: 0.0,
            coupon_validity_days: 0,
            coupon_group_id: None,
            coupon_expires_in_days: 0,
            coupon_code: String::new(),
            coupon_status: String::new(),
            coupon_error: String::new(),
            coupon_expires_at: 0.0,
            coupon_attempts: 0,
            external_user_id: 0,
        }
    }

    #[test]
    fn skips_sender_when_day_quota_is_used_up() {
        let (_dir, state) = setup();
        let campaign = state.db.campaign(1).unwrap().unwrap();
        let picked = choose_sender(&state, &campaign, &job(1), db::now())
            .unwrap()
            .unwrap();
        assert_eq!(picked.0.id, 2);
    }

    #[test]
    fn respects_task_cap_and_gap() {
        let (_dir, state) = setup();
        let conn = state.db.open().unwrap();
        // b 已经在本任务发了 2 封，达到 per_sender_cap
        for _ in 0..2 {
            conn.execute(
                "INSERT INTO jobs (campaign_id, recipient_id, sender_id, to_email, subject, body,
                                   format, status, scheduled_at)
                 VALUES (1, 1, 2, 'r@example.com', 's', 'b', 'text', 'sent', 1)",
                [],
            )
            .unwrap();
        }
        // a 刚发过，未达到 gap
        conn.execute(
            "UPDATE senders SET sent_today = 0, last_sent_at = ?1 WHERE id = 1",
            [db::now() - 1.0],
        )
        .unwrap();
        drop(conn);

        let campaign = state.db.campaign(1).unwrap().unwrap();
        assert!(choose_sender(&state, &campaign, &job(1), db::now())
            .unwrap()
            .is_none());
    }

    #[test]
    fn claims_each_job_once() {
        let (_dir, state) = setup();
        let conn = state.db.open().unwrap();
        for _ in 0..2 {
            conn.execute(
                "INSERT INTO jobs (campaign_id, recipient_id, sender_id, to_email, subject, body,
                                   format, status, scheduled_at)
                 VALUES (1, 1, 2, 'r@example.com', 's', 'b', 'text', 'queued', 1)",
                [],
            )
            .unwrap();
        }
        drop(conn);

        let first = state.db.claim_next_job(1, db::now()).unwrap().unwrap();
        let second = state.db.claim_next_job(1, db::now()).unwrap().unwrap();
        assert_ne!(first.id, second.id);
        assert!(state.db.claim_next_job(1, db::now()).unwrap().is_none());
    }

    #[test]
    fn sender_lease_blocks_duplicate_sender() {
        let (_dir, state) = setup();
        let campaign = state.db.campaign(1).unwrap().unwrap();
        let first = choose_sender(&state, &campaign, &job(1), db::now())
            .unwrap()
            .unwrap();
        assert_eq!(first.0.id, 2);

        // 2 号被当前租约占用，1 号今日配额已满 → 没有可用账号
        assert!(choose_sender(&state, &campaign, &job(1), db::now())
            .unwrap()
            .is_none());

        drop(first);
        let third = choose_sender(&state, &campaign, &job(1), db::now())
            .unwrap()
            .unwrap();
        assert_eq!(third.0.id, 2);
    }
}

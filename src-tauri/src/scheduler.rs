//! 单 worker 群发循环（规范 §17.3）。
//!
//! 全局只跑一个循环：挑一个 running campaign → 挑一个到期 job → 挑可用账号 →
//! 换票 → SMTP → 按结果落库 → 等 `gap_seconds`。暂停/终止只改数据库状态。

use crate::{
    api::AppState,
    db::{self, CampaignDto, JobDto, SenderDto},
    oauth,
    smtp::{self, SendFailure, SendOutcome},
    templates,
    tokens::TokenError,
};
use std::time::{Duration, Instant};

pub fn spawn(state: AppState) {
    tokio::spawn(async move {
        tracing::info!("群发 worker 已启动");
        let mut last_maintenance = Instant::now();
        loop {
            if last_maintenance.elapsed() >= Duration::from_secs(60) {
                if let Err(err) = state.db.maintenance() {
                    tracing::warn!("worker 维护失败: {err}");
                }
                last_maintenance = Instant::now();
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
    });
}

async fn tick(state: &AppState, campaign: &CampaignDto) -> anyhow::Result<Duration> {
    let now = db::now();
    let Some(job) = state.db.next_queued_job(campaign.id, now)? else {
        state.db.finish_campaign_if_idle(campaign.id)?;
        return Ok(Duration::from_secs(2));
    };

    let Some(sender) = choose_sender(state, campaign, &job, db::now())? else {
        tracing::warn!(
            "campaign {} 没有可用账号（配额/冷却/间隔），30 秒后重试",
            campaign.id
        );
        return Ok(Duration::from_secs(30));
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

    let outcome = deliver(&job, &sender, &token).await;

    match outcome {
        SendOutcome::Sent { message_id, .. } => {
            mark_sent(state, campaign, &job, &sender, &message_id)?;
            let sent = campaign.sent + 1;
            if campaign.batch_size > 0
                && campaign.batch_interval > 0.0
                && sent % campaign.batch_size == 0
            {
                return Ok(Duration::from_secs_f64(campaign.batch_interval));
            }
            Ok(Duration::from_secs_f64(campaign.gap_seconds.max(0.5)))
        }
        SendOutcome::Failed(SendFailure::Auth(detail)) => {
            // 换一次票再试；仍失败说明授权已废。
            state.tokens.invalidate(sender.id);
            match state
                .tokens
                .get(&state.http, &state.db, sender.id, oauth::SCOPE_SMTP)
                .await
            {
                Ok(token) => match deliver(&job, &sender, &token).await {
                    SendOutcome::Sent { message_id, .. } => {
                        mark_sent(state, campaign, &job, &sender, &message_id)?;
                        Ok(Duration::from_secs_f64(campaign.gap_seconds.max(0.5)))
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

async fn deliver(job: &JobDto, sender: &SenderDto, token: &str) -> SendOutcome {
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
    match tokio::task::spawn_blocking(move || smtp::send(&outgoing, &token)).await {
        Ok(outcome) => outcome,
        Err(err) => SendOutcome::Failed(SendFailure::Retryable(format!(
            "发送线程异常: {err}"
        ))),
    }
}

fn choose_sender(
    state: &AppState,
    campaign: &CampaignDto,
    job: &JobDto,
    now: f64,
) -> anyhow::Result<Option<SenderDto>> {
    let mut ids = vec![job.sender_id];
    for id in &campaign.sender_ids {
        if *id != job.sender_id {
            ids.push(*id);
        }
    }

    for id in ids {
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
        return Ok(Some(sender));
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
        }
    }

    #[test]
    fn skips_sender_when_day_quota_is_used_up() {
        let (_dir, state) = setup();
        let campaign = state.db.campaign(1).unwrap().unwrap();
        let picked = choose_sender(&state, &campaign, &job(1), db::now())
            .unwrap()
            .unwrap();
        assert_eq!(picked.id, 2);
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
}

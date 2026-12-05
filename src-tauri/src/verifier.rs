//! 自动 IMAP 核对：每 60 秒挑最多 5 封「已发送但未核对」的邮件，
//! 在对应账号的 Sent 文件夹确认收件人 + 主题。首次等待 20 秒，给服务器存档时间。
//!
//! 未找到不会无限重试：`jobs.imap_attempts` 达到 3 次后停止；手动「核对 Sent」仍可重试。

use crate::{api::AppState, config, db, imap_check, oauth, tokens::TokenError};
use std::time::Duration;

pub fn spawn(state: AppState) {
    if !config::imap_auto() {
        tracing::info!("自动 IMAP 核对已关闭（MAILER_IMAP_AUTO=0）");
        return;
    }
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(20)).await;
        loop {
            if let Err(err) = verify_round(&state).await {
                tracing::warn!("自动 IMAP 核对失败: {err}");
            }
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
}

async fn verify_round(state: &AppState) -> anyhow::Result<()> {
    let jobs = state.db.jobs_to_verify(db::now(), 5)?;
    for job in jobs {
        let token = match state
            .tokens
            .get(&state.http, &state.db, job.sender_id, oauth::SCOPE_IMAP)
            .await
        {
            Ok(token) => token,
            Err(TokenError::OAuth(err)) => {
                tracing::warn!(
                    "自动核对暂停：账号 {} 的 IMAP token 失败：{}",
                    job.sender_email,
                    err.detail()
                );
                break;
            }
            Err(err) => {
                tracing::warn!("自动核对暂停：{err}");
                break;
            }
        };

        let email = job.sender_email.clone();
        let to = job.to_email.clone();
        let subject = job.subject.clone();
        let sent_at = job.sent_at;
        let outcome = tokio::task::spawn_blocking(move || {
            imap_check::check_sent(&email, &token, &to, &subject, sent_at)
        })
        .await;

        match outcome {
            Ok(Ok(true)) => {
                state.db.mark_job_verified(job.id)?;
                state.db.insert_event(
                    Some(job.id),
                    Some(job.sender_id),
                    "info",
                    "imap_verified",
                    "auto",
                )?;
                tracing::info!(
                    "自动核对通过：job={} to={} subject={}",
                    job.id,
                    job.to_email,
                    job.subject
                );
            }
            Ok(Ok(false)) => {
                state.db.mark_job_imap_attempt(job.id)?;
                tracing::debug!("自动核对未找到：job={} to={}", job.id, job.to_email);
            }
            Ok(Err(err)) => {
                state.db.mark_job_imap_attempt(job.id)?;
                tracing::warn!("自动核对出错：job={} {err}", job.id);
            }
            Err(err) => {
                state.db.mark_job_imap_attempt(job.id)?;
                tracing::warn!("自动核对线程失败：job={} {err}", job.id);
            }
        }
    }
    Ok(())
}

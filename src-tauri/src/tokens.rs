//! access_token 缓存。规范 §9.1：提前 5 分钟刷新。
//!
//! 换票成功时如果微软返回了新的 `refresh_token`，立即回写数据库（R10），
//! 避免下一次用已被轮换掉的旧 token。

use crate::{
    db::Db,
    oauth::{self, OAuthError},
};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

const REFRESH_MARGIN: i64 = 300;
const MIN_TTL: i64 = 60;

#[derive(Default)]
pub struct TokenCache {
    entries: Mutex<HashMap<(i64, String), Entry>>,
}

struct Entry {
    token: String,
    expires_at: Instant,
}

#[derive(Debug, thiserror::Error)]
pub enum TokenError {
    #[error("{0}")]
    OAuth(#[from] OAuthError),
    #[error("{0}")]
    Db(#[from] anyhow::Error),
    #[error("{0}")]
    NotFound(String),
}

impl TokenCache {
    pub async fn get(
        &self,
        http: &reqwest::Client,
        db: &Db,
        sender_id: i64,
        scope: &str,
    ) -> Result<String, TokenError> {
        let key = (sender_id, scope.to_string());
        match self.entries.lock().expect("token cache poisoned").get(&key) {
            Some(entry) if entry.expires_at > Instant::now() => return Ok(entry.token.clone()),
            _ => {}
        }

        let (_, client_id, refresh_token) = db
            .sender_secret(sender_id)?
            .ok_or_else(|| TokenError::NotFound("账号不存在".to_string()))?;

        let token = oauth::refresh_token_with_scope(http, &client_id, &refresh_token, scope).await?;

        // 只要返回了新值就回写；旧 token 可能已经被微软作废。
        let rotated = token
            .refresh_token
            .as_deref()
            .filter(|next| *next != refresh_token);
        db.record_verify_ok(sender_id, rotated)?;

        let ttl = (token.expires_in - REFRESH_MARGIN).max(MIN_TTL);
        self.entries.lock().expect("token cache poisoned").insert(
            key,
            Entry {
                token: token.access_token.clone(),
                expires_at: Instant::now() + Duration::from_secs(ttl as u64),
            },
        );

        Ok(token.access_token)
    }

    pub fn invalidate(&self, sender_id: i64) {
        self.entries
            .lock()
            .expect("token cache poisoned")
            .retain(|(id, _), _| *id != sender_id);
    }
}

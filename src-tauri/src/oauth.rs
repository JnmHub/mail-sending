//! 微软个人账号 OAuth2 换票。
//! 规范 §2：必须用 `consumers` 端点；scope 为 SMTP.Send + offline_access。

use serde_json::Value;

pub const TOKEN_URL: &str =
    "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
pub const SCOPE_SMTP: &str = "https://outlook.office.com/SMTP.Send offline_access";
pub const SCOPE_IMAP: &str = "https://outlook.office.com/IMAP.AccessAsUser.All offline_access";

#[derive(Debug, Clone)]
pub struct TokenSet {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: i64,
    pub scope: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum OAuthError {
    #[error("网络错误: {0}")]
    Network(#[from] reqwest::Error),
    #[error("{code}: {detail}")]
    Provider { code: String, detail: String },
}

impl OAuthError {
    pub fn code(&self) -> Option<&str> {
        match self {
            OAuthError::Provider { code, .. } => Some(code),
            OAuthError::Network(_) => None,
        }
    }

    pub fn detail(&self) -> String {
        match self {
            OAuthError::Provider { detail, .. } => detail.clone(),
            OAuthError::Network(err) => err.to_string(),
        }
    }
}

pub async fn refresh_token(
    http: &reqwest::Client,
    client_id: &str,
    refresh_token: &str,
) -> Result<TokenSet, OAuthError> {
    refresh_token_with_scope(http, client_id, refresh_token, SCOPE_SMTP).await
}

pub async fn refresh_token_with_scope(
    http: &reqwest::Client,
    client_id: &str,
    refresh_token: &str,
    scope: &str,
) -> Result<TokenSet, OAuthError> {
    let response = http
        .post(TOKEN_URL)
        .form(&[
            ("client_id", client_id),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("scope", scope),
        ])
        .send()
        .await?;

    let status = response.status();
    let body = response.text().await?;
    let json: Value = serde_json::from_str(&body).map_err(|_| OAuthError::Provider {
        code: format!("http_{}", status.as_u16()),
        detail: body.chars().take(200).collect(),
    })?;

    if let Some(access_token) = json.get("access_token").and_then(Value::as_str) {
        return Ok(TokenSet {
            access_token: access_token.to_string(),
            refresh_token: json
                .get("refresh_token")
                .and_then(Value::as_str)
                .map(str::to_string),
            expires_in: json
                .get("expires_in")
                .and_then(Value::as_i64)
                .unwrap_or(3599),
            scope: json.get("scope").and_then(Value::as_str).map(str::to_string),
        });
    }

    Err(OAuthError::Provider {
        code: json
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("unknown_error")
            .to_string(),
        detail: json
            .get("error_description")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
    })
}

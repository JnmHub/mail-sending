use crate::{
    config,
    credentials,
    db::{self, Db, SenderDto},
    oauth,
    smtp::{self, SendFailure, SendOutcome},
    tokens::{TokenCache, TokenError},
};
use axum::{
    extract::{Path, State},
    http::{HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tower_http::cors::{AllowOrigin, Any, CorsLayer};

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub http: reqwest::Client,
    pub tokens: Arc<TokenCache>,
}

impl AppState {
    pub fn new(db: Db) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("构建 HTTP 客户端失败");
        Self {
            db: Arc::new(db),
            http,
            tokens: Arc::new(TokenCache::default()),
        }
    }
}

pub fn router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list([
            // Tauri 生产环境（Windows / Android 为 http://tauri.localhost）
            HeaderValue::from_static("http://tauri.localhost"),
            HeaderValue::from_static("tauri://localhost"),
            // Vite 开发服务器（浏览器直连时）
            HeaderValue::from_static("http://localhost:1420"),
            HeaderValue::from_static("http://127.0.0.1:1420"),
        ]))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers(Any);

    Router::new()
        .route("/api/mailer/health", get(health))
        .route("/api/mailer/senders", get(list_senders))
        .route("/api/mailer/senders/import", post(import_senders))
        .route("/api/mailer/senders/{id}", patch(patch_sender))
        .route("/api/mailer/senders/{id}/verify", post(verify_sender))
        .route("/api/mailer/senders/{id}/test-send", post(test_send))
        .layer(cors)
        .with_state(state)
}

pub async fn serve(listener: std::net::TcpListener, state: AppState) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::from_std(listener)?;
    axum::serve(listener, router(state)).await?;
    Ok(())
}

struct ApiError {
    status: StatusCode,
    code: &'static str,
    detail: String,
}

impl ApiError {
    fn new(status: StatusCode, code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            status,
            code,
            detail: detail.into(),
        }
    }

    fn bad(code: &'static str, detail: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code, detail)
    }

    fn db(err: impl std::fmt::Display) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "db_error", err.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({ "error": self.code, "detail": self.detail })),
        )
            .into_response()
    }
}

async fn health(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let senders = state.db.count_senders().map_err(ApiError::db)?;
    Ok(Json(json!({
        "ok": true,
        "version": env!("CARGO_PKG_VERSION"),
        "senders": senders,
        "credentials_path": config::credentials_path().display().to_string(),
        "db_path": config::db_path().display().to_string(),
        "port": config::port(),
    })))
}

async fn list_senders(State(state): State<AppState>) -> Result<Json<Vec<SenderDto>>, ApiError> {
    Ok(Json(state.db.list_senders().map_err(ApiError::db)?))
}

#[derive(Debug, Deserialize)]
struct ImportBody {
    path: Option<String>,
    text: Option<String>,
    replace: Option<bool>,
}

async fn import_senders(
    State(state): State<AppState>,
    Json(body): Json<ImportBody>,
) -> Result<Json<Value>, ApiError> {
    let (text, source) = match body.text.as_deref().map(str::trim) {
        Some(text) if !text.is_empty() => (text.to_string(), "<inline>".to_string()),
        _ => {
            let path = body
                .path
                .as_deref()
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(config::credentials_path);
            let text = std::fs::read_to_string(&path).map_err(|err| {
                ApiError::bad(
                    "read_failed",
                    format!("读取凭据文件失败：{}（{err}）", path.display()),
                )
            })?;
            (text, path.display().to_string())
        }
    };

    if text.len() > 5 * 1024 * 1024 {
        return Err(ApiError::bad("file_too_large", "凭据文件超过 5 MB"));
    }

    let report = credentials::parse_text(&text);
    let stats = state
        .db
        .import_credentials(&report.credentials, body.replace.unwrap_or(false))
        .map_err(ApiError::db)?;

    let issues: Vec<Value> = report
        .issues
        .iter()
        .take(50)
        .map(|issue| json!({ "line": issue.line, "reason": issue.reason }))
        .collect();

    Ok(Json(json!({
        "path": source,
        "total": stats.total,
        "added": stats.added,
        "updated": stats.updated,
        "skipped": stats.skipped,
        "invalid": report.issues.len(),
        "issues": issues,
    })))
}

async fn verify_sender(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let (email, client_id, refresh_token) = state
        .db
        .sender_secret(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "账号不存在"))?;

    match oauth::refresh_token(&state.http, &client_id, &refresh_token).await {
        Ok(token) => {
            state
                .db
                .record_verify_ok(id, token.refresh_token.as_deref())
                .map_err(ApiError::db)?;
            Ok(Json(json!({
                "ok": true,
                "email": email,
                "expires_in": token.expires_in,
                "scope": token.scope,
            })))
        }
        Err(err) => {
            let code = err.code().unwrap_or("network_error").to_string();
            let detail = err.detail();
            let target_state = match code.as_str() {
                "invalid_grant" => Some("dead"),
                "interaction_required" => Some("blocked"),
                _ => None,
            };
            state
                .db
                .record_verify_err(id, target_state, &detail)
                .map_err(ApiError::db)?;

            if code == "invalid_client" {
                return Err(ApiError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "invalid_client",
                    detail,
                ));
            }
            if err.code().is_none() {
                return Err(ApiError::new(
                    StatusCode::BAD_GATEWAY,
                    "network_error",
                    detail,
                ));
            }

            Ok(Json(json!({
                "ok": false,
                "email": email,
                "error": code,
                "detail": detail,
            })))
        }
    }
}

#[derive(Debug, Deserialize)]
struct PatchSenderBody {
    display_name: Option<String>,
    day_quota: Option<i64>,
    enabled: Option<bool>,
}

async fn patch_sender(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<PatchSenderBody>,
) -> Result<Json<SenderDto>, ApiError> {
    if let Some(name) = body.display_name.as_deref() {
        if name.trim().chars().count() > 80 {
            return Err(ApiError::bad("invalid_display_name", "显示名最长 80 个字符"));
        }
    }
    if let Some(quota) = body.day_quota {
        if !(0..=50).contains(&quota) {
            return Err(ApiError::bad("invalid_quota", "日配额必须在 0–50 之间"));
        }
    }
    if state.db.sender(id).map_err(ApiError::db)?.is_none() {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "账号不存在",
        ));
    }

    let display_name = body.display_name.as_deref().map(str::trim);
    state
        .db
        .patch_sender(id, display_name, body.day_quota, body.enabled)
        .map_err(ApiError::db)?;

    let updated = state
        .db
        .sender(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "账号不存在"))?;
    Ok(Json(updated))
}

#[derive(Debug, Deserialize)]
struct TestSendBody {
    to: String,
    subject: String,
    text: String,
    #[serde(default)]
    html: Option<String>,
    #[serde(default)]
    display_name: Option<String>,
}

async fn test_send(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<TestSendBody>,
) -> Result<Json<Value>, ApiError> {
    let sender = state
        .db
        .sender(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "账号不存在"))?;

    if !sender.enabled {
        return Ok(Json(
            json!({ "ok": false, "error": "disabled", "detail": "账号已停用" }),
        ));
    }
    if sender.state == "dead" || sender.state == "blocked" {
        return Ok(Json(json!({
            "ok": false,
            "error": "unavailable",
            "detail": format!("账号状态为 {}，不能发信", sender.state),
        })));
    }
    if sender.state == "throttled" && sender.cooldown_remaining > 0 {
        return Ok(Json(json!({
            "ok": false,
            "error": "throttled",
            "detail": format!("冷却中，剩余 {} 秒", sender.cooldown_remaining),
        })));
    }
    if sender.sent_today >= sender.day_quota {
        return Ok(Json(json!({
            "ok": false,
            "error": "quota_exceeded",
            "detail": format!("今日配额已用完（{}/{}）", sender.sent_today, sender.day_quota),
        })));
    }

    let to = body.to.trim();
    let subject = body.subject.trim();
    let text = body.text.trim();
    if to.is_empty() || !to.contains('@') || to.contains(',') || to.contains(';') {
        return Err(ApiError::bad("invalid_recipient", "收件人必须是单个有效邮箱"));
    }
    if subject.is_empty() || subject.chars().count() > 300 {
        return Err(ApiError::bad("invalid_subject", "主题不能为空且不超过 300 字"));
    }
    if text.is_empty() || text.chars().count() > 200_000 {
        return Err(ApiError::bad("invalid_body", "正文不能为空且不超过 20 万字"));
    }

    let display_name = body
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| sender.display_name.trim());
    if display_name.is_empty() {
        return Err(ApiError::bad(
            "missing_display_name",
            "请先设置发件人显示名（裸地址容易进垃圾箱）",
        ));
    }

    let warnings = smtp::content_warnings(subject, text);
    let html = body
        .html
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);

    for attempt in 0..2 {
        let token = match state.tokens.get(&state.http, &state.db, id).await {
            Ok(token) => token,
            Err(TokenError::OAuth(err)) => return handle_oauth_failure(&state, id, err),
            Err(TokenError::Db(err)) => return Err(ApiError::db(err)),
            Err(TokenError::NotFound(detail)) => {
                return Err(ApiError::new(StatusCode::NOT_FOUND, "not_found", detail))
            }
        };

        let outgoing = smtp::Outgoing {
            from_email: sender.email.clone(),
            from_name: display_name.to_string(),
            to: to.to_string(),
            subject: subject.to_string(),
            text: text.to_string(),
            html: html.clone(),
        };
        let token_for_send = token.clone();
        let outcome = tokio::task::spawn_blocking(move || smtp::send(&outgoing, &token_for_send))
            .await
            .map_err(|err| {
                ApiError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "worker_failed",
                    err.to_string(),
                )
            })?;

        match outcome {
            SendOutcome::Sent {
                message_id,
                warnings: send_warnings,
            } => {
                let at = db::now();
                state.db.record_send_ok(id, at).map_err(ApiError::db)?;
                state
                    .db
                    .insert_event(
                        Some(id),
                        "info",
                        "send",
                        &format!("to={to} message_id={message_id}"),
                    )
                    .map_err(ApiError::db)?;
                return Ok(Json(json!({
                    "ok": true,
                    "message_id": message_id,
                    "warnings": if send_warnings.is_empty() { warnings } else { send_warnings },
                    "sent_today": sender.sent_today + 1,
                    "day_quota": sender.day_quota,
                })));
            }
            SendOutcome::Failed(SendFailure::Invalid(detail)) => {
                return Err(ApiError::bad("invalid_input", detail))
            }
            SendOutcome::Failed(failure) => {
                let code = failure.code();
                let detail = failure.detail().to_string();
                match failure {
                    SendFailure::Throttled(_) => {
                        state
                            .db
                            .record_send_throttled(id, db::now(), &detail)
                            .map_err(ApiError::db)?;
                    }
                    SendFailure::Auth(_) if attempt == 0 => {
                        // 规范 §3.3：token 无效时重换票重试一次。
                        state.tokens.invalidate(id);
                        continue;
                    }
                    SendFailure::Auth(_) => {
                        state.db.record_send_dead(id, &detail).map_err(ApiError::db)?;
                    }
                    SendFailure::Rejected(_) | SendFailure::Retryable(_) => {
                        state.db.record_send_fail(id, &detail).map_err(ApiError::db)?;
                    }
                    SendFailure::Invalid(_) => unreachable!(),
                }

                let level = if code == "throttled" { "warn" } else { "error" };
                state
                    .db
                    .insert_event(
                        Some(id),
                        level,
                        "send_failed",
                        &format!("to={to} code={code} {detail}"),
                    )
                    .map_err(ApiError::db)?;
                return Ok(Json(json!({
                    "ok": false,
                    "error": code,
                    "detail": detail,
                    "warnings": warnings,
                })));
            }
        }
    }

    Ok(Json(json!({
        "ok": false,
        "error": "auth_failed",
        "detail": "重换票后仍然认证失败",
    })))
}

fn handle_oauth_failure(
    state: &AppState,
    id: i64,
    err: oauth::OAuthError,
) -> Result<Json<Value>, ApiError> {
    let code = err.code().unwrap_or("network_error").to_string();
    let detail = err.detail();
    let target_state = match code.as_str() {
        "invalid_grant" => Some("dead"),
        "interaction_required" => Some("blocked"),
        _ => None,
    };
    state
        .db
        .record_verify_err(id, target_state, &detail)
        .map_err(ApiError::db)?;

    if code == "invalid_client" {
        return Err(ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "invalid_client",
            detail,
        ));
    }
    if err.code().is_none() {
        return Err(ApiError::new(
            StatusCode::BAD_GATEWAY,
            "network_error",
            detail,
        ));
    }

    Ok(Json(json!({
        "ok": false,
        "error": code,
        "detail": detail,
    })))
}

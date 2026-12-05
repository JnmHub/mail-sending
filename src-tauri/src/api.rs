use crate::{
    config,
    credentials,
    db::{Db, SenderDto},
    oauth,
};
use axum::{
    extract::{Path, State},
    http::{HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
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
        .route("/api/mailer/senders/{id}/verify", post(verify_sender))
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

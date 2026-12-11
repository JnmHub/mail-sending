use crate::{
    campaigns, config, coupons, credentials,
    db::{
        self, CampaignDto, CampaignStats, Db, GroupDto, JobDetailDto, JobDto,
        NewCampaignAttachment, SenderDto, TemplateDto,
    },
    excel, imap_check, oauth, ops, recipients, scheduler,
    smtp::{self, SendFailure, SendOutcome},
    sub2api::{self, CustomerFilter},
    templates,
    tokens::{TokenCache, TokenError},
    verifier,
};
use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use axum::{
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderValue, Method, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use futures_util::Stream;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    convert::Infallible,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tower_http::cors::{AllowOrigin, Any, CorsLayer};

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub http: reqwest::Client,
    pub tokens: Arc<TokenCache>,
    pub sender_busy: Arc<Mutex<HashSet<i64>>>,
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
            sender_busy: Arc::new(Mutex::new(HashSet::new())),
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
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers(Any);

    Router::new()
        .route("/api/mailer/health", get(health))
        .route("/api/mailer/senders", get(list_senders))
        .route("/api/mailer/senders/import", post(import_senders))
        .route("/api/mailer/senders/bulk", post(bulk_senders))
        .route("/api/mailer/senders/{id}", patch(patch_sender))
        .route("/api/mailer/senders/{id}/verify", post(verify_sender))
        .route("/api/mailer/senders/{id}/test-send", post(test_send))
        .route(
            "/api/mailer/senders/{id}/scan-bounces",
            post(scan_bounces),
        )
        .route(
            "/api/mailer/groups",
            get(list_groups).post(create_group),
        )
        .route(
            "/api/mailer/groups/{id}",
            patch(rename_group).delete(delete_group),
        )
        .route(
            "/api/mailer/groups/{id}/duplicate",
            post(duplicate_group),
        )
        .route("/api/mailer/recipients", get(list_recipients))
        .route("/api/mailer/recipients/import", post(import_recipients))
        .route("/api/mailer/recipients/bulk", post(bulk_recipients))
        .route(
            "/api/mailer/recipients/import-to-unsubscribe",
            post(import_unsubscribe),
        )
        .route("/api/mailer/recipients/{id}", delete(delete_recipient))
        .route(
            "/api/mailer/templates",
            get(list_templates).post(create_template),
        )
        .route("/api/mailer/templates/bulk", post(bulk_templates))
        .route(
            "/api/mailer/templates/{id}",
            patch(update_template).delete(delete_template),
        )
        .route(
            "/api/mailer/templates/{id}/duplicate",
            post(duplicate_template),
        )
        .route(
            "/api/mailer/templates/{id}/preview",
            post(preview_template),
        )
        .route(
            "/api/mailer/campaigns",
            get(list_campaigns).post(create_campaign),
        )
        .route("/api/mailer/campaigns/bulk", post(bulk_campaigns))
        .route("/api/mailer/campaigns/estimate", post(estimate_campaign))
        .route("/api/mailer/campaigns/{id}/start", post(start_campaign))
        .route("/api/mailer/campaigns/{id}/pause", post(pause_campaign))
        .route("/api/mailer/campaigns/{id}/resume", post(resume_campaign))
        .route("/api/mailer/campaigns/{id}/abort", post(abort_campaign))
        .route("/api/mailer/campaigns/{id}/jobs", get(list_jobs))
        .route(
            "/api/mailer/campaigns/{id}/jobs/{job_id}",
            get(get_campaign_job).patch(patch_campaign_job),
        )
        .route("/api/mailer/campaigns/{id}/stats", get(campaign_stats))
        .route(
            "/api/mailer/coupons/rules",
            get(list_coupon_rules).post(create_coupon_rule),
        )
        .route(
            "/api/mailer/coupons/rules/{id}",
            patch(update_coupon_rule).delete(delete_coupon_rule),
        )
        .route(
            "/api/mailer/settings/scheduler",
            get(get_scheduler_settings).put(save_scheduler_settings),
        )
        .route("/api/mailer/attachments/upload", post(upload_attachment))
        .route(
            "/api/mailer/ops/settings",
            get(ops_settings).put(save_ops_settings),
        )
        .route("/api/mailer/ops/sample", post(sample_ops))
        .route("/api/mailer/ops/report", get(ops_report))
        .route("/api/mailer/ops/wallets/merge", post(merge_ops_wallets))
        .route("/api/mailer/ops/wallets/split", post(split_ops_wallet))
        .route(
            "/api/mailer/ops/manual-cost",
            put(set_manual_cost).delete(delete_manual_cost),
        )
        .route(
            "/api/mailer/campaigns/{id}/check-sent",
            post(check_campaign_sent),
        )
        .route(
            "/api/mailer/integrations/sub2api",
            get(sub2api_settings).put(save_sub2api_settings),
        )
        .route(
            "/api/mailer/integrations/sub2api/test",
            post(test_sub2api),
        )
        .route(
            "/api/mailer/integrations/sub2api/sync",
            post(sync_sub2api),
        )
        .route(
            "/api/mailer/integrations/sub2api/customers",
            get(list_sub2api_customers),
        )
        .route(
            "/api/mailer/integrations/sub2api/import",
            post(import_sub2api_customers),
        )
        .route(
            "/api/mailer/campaigns/{id}/stats/stream",
            get(campaign_stats_stream),
        )
        .layer(cors)
        // 账号池粘贴导入可能很大，关闭 axum 默认 2 MB JSON 限制。
        .layer(DefaultBodyLimit::disable())
        .with_state(state)
}

pub async fn serve(listener: std::net::TcpListener, state: AppState) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::from_std(listener)?;
    scheduler::spawn(state.clone());
    ops::spawn(state.clone());
    verifier::spawn(state.clone());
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
        let token = match state
            .tokens
            .get(&state.http, &state.db, id, oauth::SCOPE_SMTP)
            .await
        {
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
        let outcome = tokio::task::spawn_blocking(move || {
            smtp::send(&outgoing, &[], &[], &token_for_send)
        })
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
                        None,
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
                        None,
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

#[derive(Debug, Deserialize)]
struct RecipientQuery {
    #[serde(default)]
    group_id: i64,
    #[serde(default)]
    state: String,
    #[serde(default)]
    q: String,
    page: Option<i64>,
    page_size: Option<i64>,
}

async fn list_recipients(
    State(state): State<AppState>,
    Query(query): Query<RecipientQuery>,
) -> Result<Json<Value>, ApiError> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(50).clamp(1, 200);
    let offset = (page - 1) * page_size;
    let group_id = query.group_id.max(0);
    let (items, total) = state
        .db
        .list_recipients(
            group_id,
            query.state.trim(),
            query.q.trim(),
            page_size,
            offset,
        )
        .map_err(ApiError::db)?;
    let counts = state
        .db
        .recipient_counts(group_id)
        .map_err(ApiError::db)?
        .into_iter()
        .map(|(name, count)| json!({ "state": name, "count": count }))
        .collect::<Vec<_>>();
    Ok(Json(json!({
        "items": items,
        "total": total,
        "page": page,
        "page_size": page_size,
        "group_id": group_id,
        "counts": counts,
    })))
}

#[derive(Debug, Deserialize)]
struct ImportRecipientsBody {
    #[serde(default)]
    text: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    tags: String,
    #[serde(default)]
    group_id: i64,
}

async fn import_recipients(
    State(state): State<AppState>,
    Json(body): Json<ImportRecipientsBody>,
) -> Result<Json<Value>, ApiError> {
    let group_id = body.group_id.max(0);
    if group_id > 0 && state.db.group(group_id).map_err(ApiError::db)?.is_none() {
        return Err(ApiError::bad("invalid_group", "分组不存在"));
    }

    let source;
    let (rows, issues) = if !body.path.trim().is_empty() {
        let path = body.path.trim();
        source = path.to_string();
        let extension = std::path::Path::new(path)
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(extension.as_str(), "xlsx" | "xls" | "xlsm") {
            excel::parse_xlsx(path).map_err(|err| ApiError::bad("read_failed", err))?
        } else {
            let text = std::fs::read_to_string(path).map_err(|err| {
                ApiError::bad(
                    "read_failed",
                    format!("读取文件失败：{path}（{err}）"),
                )
            })?;
            recipients::parse_text(&text)
        }
    } else {
        source = "<inline>".to_string();
        recipients::parse_text(&body.text)
    };

    if rows.is_empty() && issues.is_empty() {
        return Err(ApiError::bad("empty", "没有可导入的内容"));
    }

    let stats = state
        .db
        .import_recipients(&rows, body.tags.trim(), group_id)
        .map_err(ApiError::db)?;
    let issues = issues
        .iter()
        .take(50)
        .map(|issue| json!({ "line": issue.line, "reason": issue.reason }))
        .collect::<Vec<_>>();
    Ok(Json(json!({
        "source": source,
        "group_id": group_id,
        "total": stats.total,
        "added": stats.added,
        "skipped": stats.skipped,
        "group_added": stats.group_added,
        "group_skipped": stats.group_skipped,
        "invalid": issues.len(),
        "issues": issues,
    })))
}

#[derive(Debug, Deserialize)]
struct TextBody {
    text: String,
}

async fn import_unsubscribe(
    State(state): State<AppState>,
    Json(body): Json<TextBody>,
) -> Result<Json<Value>, ApiError> {
    let (rows, issues) = recipients::parse_text(&body.text);
    let mut added = 0;
    for row in &rows {
        if state
            .db
            .unsubscribe_email(&row.email)
            .map_err(ApiError::db)?
        {
            added += 1;
        }
    }
    Ok(Json(json!({
        "total": rows.len(),
        "added": added,
        "invalid": issues.len(),
    })))
}

async fn delete_recipient(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    match state.db.delete_recipient(id) {
        Ok(true) => Ok(Json(json!({ "ok": true }))),
        Ok(false) => Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "收件人不存在",
        )),
        Err(err) => Err(ApiError::new(
            StatusCode::CONFLICT,
            "in_use",
            format!("该收件人已在发送队列中，不能删除：{err}"),
        )),
    }
}

#[derive(Debug, Deserialize)]
struct GroupBody {
    name: String,
}

async fn list_groups(State(state): State<AppState>) -> Result<Json<Vec<GroupDto>>, ApiError> {
    Ok(Json(state.db.list_groups().map_err(ApiError::db)?))
}

async fn create_group(
    State(state): State<AppState>,
    Json(body): Json<GroupBody>,
) -> Result<Json<GroupDto>, ApiError> {
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err(ApiError::bad("invalid_name", "分组名不能为空且不超过 40 字"));
    }
    let id = state
        .db
        .create_group(name)
        .map_err(|err| ApiError::bad("duplicate_name", format!("创建分组失败：{err}")))?;
    let group = state
        .db
        .group(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "分组不存在"))?;
    Ok(Json(group))
}

async fn rename_group(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<GroupBody>,
) -> Result<Json<GroupDto>, ApiError> {
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err(ApiError::bad("invalid_name", "分组名不能为空且不超过 40 字"));
    }
    state
        .db
        .rename_group(id, name)
        .map_err(|err| ApiError::bad("duplicate_name", format!("重命名失败：{err}")))?;
    let group = state
        .db
        .group(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "分组不存在"))?;
    Ok(Json(group))
}

async fn delete_group(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    match state.db.delete_group(id) {
        Ok(()) => Ok(Json(json!({ "ok": true }))),
        Err(err) => Err(ApiError::new(StatusCode::CONFLICT, "in_use", err.to_string())),
    }
}

async fn duplicate_group(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<GroupDto>, ApiError> {
    let group = state
        .db
        .duplicate_group(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "分组不存在"))?;
    Ok(Json(group))
}

#[derive(Debug, Deserialize)]
struct TemplateBody {
    name: String,
    display_name: String,
    format: String,
    subject: String,
    body: String,
}

async fn list_templates(State(state): State<AppState>) -> Result<Json<Vec<TemplateDto>>, ApiError> {
    Ok(Json(state.db.list_templates().map_err(ApiError::db)?))
}

async fn create_template(
    State(state): State<AppState>,
    Json(body): Json<TemplateBody>,
) -> Result<Json<TemplateDto>, ApiError> {
    let format = body.format.trim();
    let variables = templates::validate(
        &body.name,
        &body.display_name,
        format,
        &body.subject,
        &body.body,
    )
    .map_err(|err| ApiError::bad("invalid_template", err))?;
    let id = state
        .db
        .create_template(
            body.name.trim(),
            body.display_name.trim(),
            format,
            &body.subject,
            &body.body,
            &variables,
        )
        .map_err(ApiError::db)?;
    let template = state
        .db
        .template(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "模板不存在"))?;
    Ok(Json(template))
}

async fn update_template(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<TemplateBody>,
) -> Result<Json<TemplateDto>, ApiError> {
    let format = body.format.trim();
    let variables = templates::validate(
        &body.name,
        &body.display_name,
        format,
        &body.subject,
        &body.body,
    )
    .map_err(|err| ApiError::bad("invalid_template", err))?;
    let changed = state
        .db
        .update_template(
            id,
            body.name.trim(),
            body.display_name.trim(),
            format,
            &body.subject,
            &body.body,
            &variables,
        )
        .map_err(ApiError::db)?;
    if !changed {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "模板不存在",
        ));
    }
    let template = state
        .db
        .template(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "模板不存在"))?;
    Ok(Json(template))
}

async fn duplicate_template(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<TemplateDto>, ApiError> {
    let template = state
        .db
        .duplicate_template(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "模板不存在"))?;
    Ok(Json(template))
}

async fn delete_template(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    match state.db.delete_template(id) {
        Ok(true) => Ok(Json(json!({ "ok": true }))),
        Ok(false) => Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "模板不存在",
        )),
        Err(err) => Err(ApiError::new(
            StatusCode::CONFLICT,
            "in_use",
            format!("模板已被群发任务引用，不能删除：{err}"),
        )),
    }
}

#[derive(Debug, Deserialize)]
struct PreviewBody {
    #[serde(default)]
    recipient_id: Option<i64>,
}

async fn preview_template(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<PreviewBody>,
) -> Result<Json<Value>, ApiError> {
    let template = state
        .db
        .template(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "模板不存在"))?;

    let recipient = match body.recipient_id {
        Some(recipient_id) => state.db.recipient(recipient_id).map_err(ApiError::db)?,
        None => state
            .db
            .list_recipients(0, "", "", 1, 0)
            .map_err(ApiError::db)?
            .0
            .into_iter()
            .next(),
    };

    let (email, name) = recipient
        .map(|item| (item.email, item.name))
        .unwrap_or_else(|| ("sample@example.com".to_string(), "示例".to_string()));
    let data = {
        let mut data = templates::RenderData::new(&email, &name, &template.display_name);
        data.coupon_code = "SAMPLE-CODE".to_string();
        data.coupon_value = "10".to_string();
        data.coupon_type = "余额".to_string();
        data.coupon_expires = "长期有效".to_string();
        data.auto_message = coupons::default_message("活跃", "balance", "10");
        data.score = 72;
        data.segment = "活跃".to_string();
        data.balance = "12.50".to_string();
        data.recharged = "100.00".to_string();
        data.last_active_days = 2;
        data.created_days = 45;
        data
    };
    let subject = templates::render(&template.subject, &data);
    let body_rendered = templates::render(&template.body, &data);
    let text_preview = if template.format == "html" {
        templates::html_to_text(&body_rendered)
    } else {
        body_rendered.clone()
    };

    Ok(Json(json!({
        "subject": subject,
        "body": body_rendered,
        "text": text_preview,
        "format": template.format,
        "display_name": template.display_name,
        "recipient": { "email": email, "name": name },
    })))
}

#[derive(Debug, Deserialize)]
struct CampaignBody {
    name: String,
    template_id: i64,
    sender_ids: Vec<i64>,
    #[serde(default)]
    group_id: i64,
    per_sender_cap: Option<i64>,
    gap_seconds: Option<f64>,
    batch_size: Option<i64>,
    batch_interval: Option<f64>,
    coupon_enabled: Option<bool>,
    ignore_dedupe: Option<bool>,
    #[serde(default)]
    attachments: Vec<String>,
    #[serde(default)]
    inline_images: Vec<InlineImageInput>,
}

fn validate_campaign_input(
    state: &AppState,
    body: &CampaignBody,
) -> Result<(i64, f64, i64, f64), ApiError> {
    if body.name.trim().is_empty() {
        return Err(ApiError::bad("invalid_name", "任务名称不能为空"));
    }
    if body.sender_ids.is_empty() {
        return Err(ApiError::bad("invalid_senders", "至少选择一个发件账号"));
    }
    let mut unique = body.sender_ids.clone();
    unique.sort_unstable();
    unique.dedup();
    if unique.len() != body.sender_ids.len() {
        return Err(ApiError::bad("invalid_senders", "发件账号有重复"));
    }
    if state.db.template(body.template_id).map_err(ApiError::db)?.is_none() {
        return Err(ApiError::bad("invalid_template", "模板不存在"));
    }
    if body.group_id > 0 && state.db.group(body.group_id).map_err(ApiError::db)?.is_none() {
        return Err(ApiError::bad("invalid_group", "收件人分组不存在"));
    }
    for id in &body.sender_ids {
        if state.db.sender(*id).map_err(ApiError::db)?.is_none() {
            return Err(ApiError::bad(
                "invalid_senders",
                format!("发件账号 {id} 不存在"),
            ));
        }
    }

    let per_sender_cap = body.per_sender_cap.unwrap_or(4);
    if !(1..=50).contains(&per_sender_cap) {
        return Err(ApiError::bad("invalid_quota", "单账号配额必须在 1–50"));
    }
    let gap_seconds = body.gap_seconds.unwrap_or(3.0);
    if !(0.5..=600.0).contains(&gap_seconds) {
        return Err(ApiError::bad("invalid_gap", "同账号间隔必须在 0.5–600 秒"));
    }
    let batch_size = body.batch_size.unwrap_or(5);
    if !(0..=100).contains(&batch_size) {
        return Err(ApiError::bad("invalid_batch", "批量大小必须在 0–100"));
    }
    let batch_interval = body.batch_interval.unwrap_or(45.0);
    if !(0.0..=3600.0).contains(&batch_interval) {
        return Err(ApiError::bad("invalid_batch", "批量间隔必须在 0–3600 秒"));
    }

    Ok((per_sender_cap, gap_seconds, batch_size, batch_interval))
}

async fn list_campaigns(State(state): State<AppState>) -> Result<Json<Vec<CampaignDto>>, ApiError> {
    Ok(Json(state.db.list_campaigns().map_err(ApiError::db)?))
}

async fn create_campaign(
    State(state): State<AppState>,
    Json(body): Json<CampaignBody>,
) -> Result<Json<Value>, ApiError> {
    let (per_sender_cap, gap_seconds, batch_size, batch_interval) =
        validate_campaign_input(&state, &body)?;
    let attachments = prepare_campaign_attachments(&state, &body.attachments)?;
    let inline_images = prepare_inline_images(&state, &body.inline_images)?;
    if !inline_images.is_empty() {
        let template = state
            .db
            .template(body.template_id)
            .map_err(ApiError::db)?
            .ok_or_else(|| ApiError::bad("invalid_template", "模板不存在"))?;
        if template.format != "html" {
            return Err(ApiError::bad(
                "inline_image_needs_html",
                "正文内嵌图片只能用于 HTML 模板",
            ));
        }
    }
    let total: u64 = attachments
        .iter()
        .chain(inline_images.iter())
        .map(|item| item.size as u64)
        .sum();
    if total > MAX_ATTACHMENT_TOTAL_BYTES {
        return Err(ApiError::bad(
            "attachment_total_too_large",
            "附件和正文图片总大小不能超过 15 MB",
        ));
    }
    let id = state
        .db
        .create_campaign(
            body.name.trim(),
            body.template_id,
            &body.sender_ids,
            per_sender_cap,
            gap_seconds,
            batch_size,
            batch_interval,
            body.group_id,
            body.coupon_enabled.unwrap_or(true),
            body.ignore_dedupe.unwrap_or(false),
        )
        .map_err(ApiError::db)?;
    let mut all_attachments = attachments;
    all_attachments.extend(inline_images);
    state
        .db
        .replace_campaign_attachments(id, &all_attachments)
        .map_err(ApiError::db)?;
    let campaign = state
        .db
        .campaign(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "任务不存在"))?;
    let recipient_count = state
        .db
        .eligible_recipients(30, body.group_id, body.ignore_dedupe.unwrap_or(false))
        .map_err(ApiError::db)?
        .len() as i64;
    let estimate = campaigns::estimate(&state.db, &body.sender_ids, per_sender_cap, recipient_count)
        .map_err(|err| ApiError::bad("estimate_failed", err))?;
    Ok(Json(json!({ "campaign": campaign, "estimate": estimate })))
}

#[derive(Debug, Deserialize)]
struct EstimateBody {
    sender_ids: Vec<i64>,
    #[serde(default)]
    group_id: i64,
    per_sender_cap: Option<i64>,
    recipient_count: Option<i64>,
    #[serde(default)]
    ignore_dedupe: Option<bool>,
}

async fn estimate_campaign(
    State(state): State<AppState>,
    Json(body): Json<EstimateBody>,
) -> Result<Json<Value>, ApiError> {
    if body.sender_ids.is_empty() {
        return Err(ApiError::bad("invalid_senders", "至少选择一个发件账号"));
    }
    let per_sender_cap = body.per_sender_cap.unwrap_or(4);
    if !(1..=50).contains(&per_sender_cap) {
        return Err(ApiError::bad("invalid_quota", "单账号配额必须在 1–50"));
    }
    let recipient_count = match body.recipient_count {
        Some(count) => count,
        None => state
            .db
            .eligible_recipients(30, body.group_id, body.ignore_dedupe.unwrap_or(false))
            .map_err(ApiError::db)?
            .len() as i64,
    };
    let estimate = campaigns::estimate(&state.db, &body.sender_ids, per_sender_cap, recipient_count)
        .map_err(|err| ApiError::bad("estimate_failed", err))?;
    Ok(Json(json!({ "estimate": estimate, "recipient_count": recipient_count })))
}

async fn start_campaign(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<CampaignDto>, ApiError> {
    let updated = start_campaign_by_id(&state, id).await?;
    Ok(Json(updated))
}

async fn start_campaign_by_id(state: &AppState, id: i64) -> Result<CampaignDto, ApiError> {
    let campaign = state
        .db
        .campaign(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "任务不存在"))?;
    if campaign.coupon_enabled
        && state
            .db
            .count_enabled_coupon_rules()
            .map_err(ApiError::db)?
            > 0
    {
        sub2api_config(state)?;
    }
    match campaign.status.as_str() {
        "running" => return Ok(campaign),
        "draft" => {
            let template = state
                .db
                .template(campaign.template_id)
                .map_err(ApiError::db)?
                .ok_or_else(|| ApiError::bad("invalid_template", "模板不存在"))?;
            campaigns::build_jobs(&state.db, &campaign, &template, 30)
                .map_err(|err| ApiError::bad("build_failed", err))?;
            state.db.start_campaign(id).map_err(ApiError::db)?;
        }
        "paused" => {
            state.db.start_campaign(id).map_err(ApiError::db)?;
        }
        _ => {
            return Err(ApiError::bad(
                "invalid_status",
                "只有 draft / paused 的任务可以开始",
            ))
        }
    }
    state
        .db
        .campaign(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "任务不存在"))
}

async fn pause_campaign(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let campaign = state
        .db
        .campaign(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "任务不存在"))?;
    if campaign.status != "running" {
        return Err(ApiError::bad("invalid_status", "只有 running 的任务可以暂停"));
    }
    state
        .db
        .set_campaign_status(id, "paused")
        .map_err(ApiError::db)?;
    Ok(Json(json!({ "ok": true })))
}

async fn resume_campaign(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let campaign = state
        .db
        .campaign(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "任务不存在"))?;
    if campaign.status != "paused" {
        return Err(ApiError::bad("invalid_status", "只有 paused 的任务可以继续"));
    }
    state.db.start_campaign(id).map_err(ApiError::db)?;
    Ok(Json(json!({ "ok": true })))
}

async fn abort_campaign(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let campaign = state
        .db
        .campaign(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "任务不存在"))?;
    if matches!(campaign.status.as_str(), "done" | "aborted") {
        return Err(ApiError::bad("invalid_status", "任务已经结束"));
    }
    let aborted = state
        .db
        .abort_queued_jobs(id)
        .map_err(ApiError::db)?;
    state
        .db
        .set_campaign_status(id, "aborted")
        .map_err(ApiError::db)?;
    Ok(Json(json!({ "ok": true, "aborted": aborted })))
}

#[derive(Debug, Deserialize)]
struct Sub2ApiSettingsBody {
    base_url: String,
    #[serde(default)]
    api_key: String,
}

fn sub2api_config(state: &AppState) -> Result<(String, String), ApiError> {
    let base_url = state
        .db
        .meta_get("sub2api_base_url")
        .map_err(ApiError::db)?
        .unwrap_or_default();
    let api_key = state
        .db
        .meta_get("sub2api_admin_key")
        .map_err(ApiError::db)?
        .unwrap_or_default();
    if base_url.is_empty() || api_key.is_empty() {
        return Err(ApiError::bad(
            "not_configured",
            "请先填写 sub2api Base URL 和管理员 API Key",
        ));
    }
    Ok((base_url, api_key))
}

async fn sub2api_settings(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let base_url = state
        .db
        .meta_get("sub2api_base_url")
        .map_err(ApiError::db)?
        .unwrap_or_default();
    let key = state
        .db
        .meta_get("sub2api_admin_key")
        .map_err(ApiError::db)?
        .unwrap_or_default();
    let last_sync_at = state
        .db
        .meta_get("sub2api_last_sync")
        .map_err(ApiError::db)?
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(0.0);
    Ok(Json(json!({
        "base_url": base_url,
        "key_set": !key.is_empty(),
        "configured": !base_url.is_empty() && !key.is_empty(),
        "last_sync_at": last_sync_at,
        "customers": state.db.count_external_customers().map_err(ApiError::db)?,
    })))
}

async fn save_sub2api_settings(
    State(state): State<AppState>,
    Json(body): Json<Sub2ApiSettingsBody>,
) -> Result<Json<Value>, ApiError> {
    let base_url = body.base_url.trim().trim_end_matches('/');
    if !base_url.starts_with("http://") && !base_url.starts_with("https://") {
        return Err(ApiError::bad(
            "invalid_url",
            "Base URL 必须以 http:// 或 https:// 开头",
        ));
    }
    state
        .db
        .meta_set("sub2api_base_url", base_url)
        .map_err(ApiError::db)?;
    let api_key = body.api_key.trim();
    if !api_key.is_empty() {
        state
            .db
            .meta_set("sub2api_admin_key", api_key)
            .map_err(ApiError::db)?;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn test_sub2api(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let (base_url, api_key) = sub2api_config(&state)?;
    match sub2api::test_connection(&state.http, &base_url, &api_key).await {
        Ok(total) => Ok(Json(json!({ "ok": true, "total": total }))),
        Err(detail) => Ok(Json(
            json!({ "ok": false, "error": "request_failed", "detail": detail }),
        )),
    }
}

async fn sync_sub2api(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let (base_url, api_key) = sub2api_config(&state)?;
    let (customers, truncated) =
        match sub2api::fetch_all(&state.http, &base_url, &api_key).await {
            Ok(value) => value,
            Err(detail) => {
                return Ok(Json(
                    json!({ "ok": false, "error": "request_failed", "detail": detail }),
                ))
            }
        };
    if customers.is_empty() {
        return Ok(Json(json!({
            "ok": false,
            "error": "empty",
            "detail": "sub2api 返回 0 个用户，没有写入缓存",
        })));
    }
    let synced_at = db::now();
    state
        .db
        .upsert_external_customers(&customers, synced_at)
        .map_err(ApiError::db)?;
    state
        .db
        .meta_set("sub2api_last_sync", &synced_at.to_string())
        .map_err(ApiError::db)?;
    Ok(Json(json!({
        "ok": true,
        "fetched": customers.len(),
        "truncated": truncated,
        "synced_at": synced_at,
    })))
}

#[derive(Debug, Deserialize)]
struct CustomerQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    role: String,
    #[serde(default)]
    last_active_before: f64,
    #[serde(default)]
    last_used_before: f64,
    #[serde(default)]
    created_from: f64,
    #[serde(default)]
    created_to: f64,
    #[serde(default)]
    min_score: Option<i32>,
    #[serde(default)]
    max_score: Option<i32>,
    #[serde(default)]
    sort_by: String,
    #[serde(default)]
    sort_order: String,
    page: Option<i64>,
    page_size: Option<i64>,
}

impl CustomerQuery {
    fn filter(&self) -> CustomerFilter {
        CustomerFilter {
            q: self.q.clone(),
            status: self.status.clone(),
            role: self.role.clone(),
            last_active_before: self.last_active_before,
            last_used_before: self.last_used_before,
            created_from: self.created_from,
            created_to: self.created_to,
            min_score: self.min_score,
            max_score: self.max_score,
            sort_by: self.sort_by.clone(),
            sort_order: self.sort_order.clone(),
        }
    }
}

async fn list_sub2api_customers(
    State(state): State<AppState>,
    Query(query): Query<CustomerQuery>,
) -> Result<Json<Value>, ApiError> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(50).clamp(1, 200);
    let filter = query.filter();
    let customers = state
        .db
        .list_external_customers(&filter)
        .map_err(ApiError::db)?;
    let now = db::now();
    let min_score = filter.min_score.unwrap_or(0);
    let max_score = filter.max_score.unwrap_or(100);
    let mut scored: Vec<(i32, &'static str, sub2api::ExternalCustomer)> = customers
        .into_iter()
        .filter_map(|customer| {
            let score = sub2api::score(&customer, now);
            if score.total < min_score || score.total > max_score {
                return None;
            }
            Some((score.total, score.segment, customer))
        })
        .collect();
    let sort_by = filter.sort_by.trim();
    let desc = filter.sort_order.trim() != "asc";
    scored.sort_by(|a, b| {
        let mut ordering = match sort_by {
            "email" => a.2.email.cmp(&b.2.email),
            "last_active_at" => a
                .2
                .last_active_at
                .partial_cmp(&b.2.last_active_at)
                .unwrap_or(std::cmp::Ordering::Equal),
            "last_used_at" => a
                .2
                .last_used_at
                .partial_cmp(&b.2.last_used_at)
                .unwrap_or(std::cmp::Ordering::Equal),
            "created_at" => a
                .2
                .created_at
                .partial_cmp(&b.2.created_at)
                .unwrap_or(std::cmp::Ordering::Equal),
            "balance" => a
                .2
                .balance
                .partial_cmp(&b.2.balance)
                .unwrap_or(std::cmp::Ordering::Equal),
            "total_recharged" => a
                .2
                .total_recharged
                .partial_cmp(&b.2.total_recharged)
                .unwrap_or(std::cmp::Ordering::Equal),
            "current_concurrency" => a.2.current_concurrency.cmp(&b.2.current_concurrency),
            "status" => a.2.status.cmp(&b.2.status),
            // 默认按评分排序
            _ => a.0.cmp(&b.0),
        };
        if desc {
            ordering = ordering.reverse();
        }
        if sort_by.is_empty() || sort_by == "score" {
            // 同分时最近活跃的排前面
            let tie = a
                .2
                .last_active_at
                .partial_cmp(&b.2.last_active_at)
                .unwrap_or(std::cmp::Ordering::Equal);
            ordering = ordering.then(if desc { tie.reverse() } else { tie });
        }
        ordering.then(a.2.id.cmp(&b.2.id))
    });
    let total = scored.len() as i64;
    let offset = ((page - 1) * page_size) as usize;
    let items: Vec<Value> = scored
        .into_iter()
        .skip(offset)
        .take(page_size as usize)
        .filter_map(|(score, segment, customer)| {
            let mut value = serde_json::to_value(&customer).ok()?;
            value["score"] = json!(score);
            value["segment"] = json!(segment);
            Some(value)
        })
        .collect();
    Ok(Json(json!({
        "items": items,
        "total": total,
        "page": page,
        "page_size": page_size,
        "sort_by": if sort_by.is_empty() { "score" } else { sort_by },
        "sort_order": if desc { "desc" } else { "asc" },
    })))
}

#[derive(Debug, Deserialize)]
struct ImportCustomersBody {
    #[serde(default)]
    ids: Vec<i64>,
    #[serde(default)]
    all: bool,
    group_id: i64,
    #[serde(default)]
    filters: Option<CustomerFilter>,
}

async fn import_sub2api_customers(
    State(state): State<AppState>,
    Json(body): Json<ImportCustomersBody>,
) -> Result<Json<Value>, ApiError> {
    if body.group_id <= 0
        || state
            .db
            .group(body.group_id)
            .map_err(ApiError::db)?
            .is_none()
    {
        return Err(ApiError::bad("invalid_group", "目标分组不存在"));
    }
    let filter = body.filters.unwrap_or_default();
    let mut customers = if !body.ids.is_empty() {
        state
            .db
            .external_customers_by_ids(&body.ids)
            .map_err(ApiError::db)?
    } else if body.all {
        state
            .db
            .list_external_customers(&filter)
            .map_err(ApiError::db)?
    } else {
        return Err(ApiError::bad("empty", "没有选择客户"));
    };
    if body.all && body.ids.is_empty() {
        let now = db::now();
        let min_score = filter.min_score.unwrap_or(0);
        let max_score = filter.max_score.unwrap_or(100);
        customers.retain(|customer| {
            let score = sub2api::score(customer, now).total;
            score >= min_score && score <= max_score
        });
    }
    if customers.is_empty() {
        return Err(ApiError::bad("empty", "没有匹配的客户"));
    }
    let rows: Vec<recipients::RecipientInput> = customers
        .into_iter()
        .map(|customer| recipients::RecipientInput {
            email: customer.email,
            name: customer.username,
            tags: "sub2api".to_string(),
        })
        .collect();
    let stats = state
        .db
        .import_recipients(&rows, "sub2api", body.group_id)
        .map_err(ApiError::db)?;
    Ok(Json(json!({
        "total": stats.total,
        "added": stats.added,
        "skipped": stats.skipped,
        "group_added": stats.group_added,
        "group_skipped": stats.group_skipped,
    })))
}

#[derive(Debug, Deserialize)]
struct BulkBody {
    ids: Vec<i64>,
    action: String,
    #[serde(default)]
    group_id: i64,
    #[serde(default)]
    day_quota: i64,
}

fn bulk_payload(succeeded: usize, failed: usize, results: Vec<Value>) -> Json<Value> {
    Json(json!({
        "ok": failed == 0,
        "succeeded": succeeded,
        "failed": failed,
        "results": results,
    }))
}

fn unique_ids(ids: &[i64]) -> Vec<i64> {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    ids
}

async fn verify_one(state: &AppState, id: i64) -> Result<(), String> {
    let (_, client_id, refresh_token) = state
        .db
        .sender_secret(id)
        .map_err(|err| err.to_string())?
        .ok_or_else(|| "账号不存在".to_string())?;
    match oauth::refresh_token(&state.http, &client_id, &refresh_token).await {
        Ok(token) => {
            state
                .db
                .record_verify_ok(id, token.refresh_token.as_deref())
                .map_err(|err| err.to_string())?;
            Ok(())
        }
        Err(err) => {
            let code = err.code().unwrap_or("network_error").to_string();
            let detail = err.detail();
            let target = match code.as_str() {
                "invalid_grant" => Some("dead"),
                "interaction_required" => Some("blocked"),
                _ => None,
            };
            let _ = state.db.record_verify_err(id, target, &detail);
            Err(format!("{code}: {detail}"))
        }
    }
}

async fn bulk_senders(
    State(state): State<AppState>,
    Json(body): Json<BulkBody>,
) -> Result<Json<Value>, ApiError> {
    let ids = unique_ids(&body.ids);
    if ids.is_empty() {
        return Err(ApiError::bad("empty", "没有选择账号"));
    }
    let action = body.action.trim();
    if action == "quota" && !(0..=50).contains(&body.day_quota) {
        return Err(ApiError::bad("invalid_quota", "日配额必须在 0–50"));
    }

    let mut results = Vec::new();
    let mut succeeded = 0;
    let mut failed = 0;
    for id in ids {
        let outcome: Result<(), String> = match action {
            "verify" => verify_one(&state, id).await,
            "enable" | "disable" => state
                .db
                .patch_sender(id, None, None, Some(action == "enable"))
                .map(|changed| {
                    if !changed {
                        return Err("账号不存在".to_string());
                    }
                    Ok(())
                })
                .unwrap_or_else(|err| Err(err.to_string())),
            "quota" => state
                .db
                .patch_sender(id, None, Some(body.day_quota), None)
                .map(|changed| {
                    if !changed {
                        return Err("账号不存在".to_string());
                    }
                    Ok(())
                })
                .unwrap_or_else(|err| Err(err.to_string())),
            _ => return Err(ApiError::bad("invalid_action", "不支持的批量操作")),
        };
        match outcome {
            Ok(()) => {
                succeeded += 1;
                results.push(json!({ "id": id, "ok": true }));
            }
            Err(err) => {
                failed += 1;
                results.push(json!({ "id": id, "ok": false, "error": err }));
            }
        }
    }
    Ok(bulk_payload(succeeded, failed, results))
}

async fn bulk_recipients(
    State(state): State<AppState>,
    Json(body): Json<BulkBody>,
) -> Result<Json<Value>, ApiError> {
    let ids = unique_ids(&body.ids);
    if ids.is_empty() {
        return Err(ApiError::bad("empty", "没有选择收件人"));
    }
    let action = body.action.trim();
    if matches!(action, "add_group" | "remove_group") {
        if body.group_id <= 0 || state.db.group(body.group_id).map_err(ApiError::db)?.is_none() {
            return Err(ApiError::bad("invalid_group", "分组不存在"));
        }
    }

    let mut results = Vec::new();
    let mut succeeded = 0;
    let mut failed = 0;
    for id in ids {
        let outcome: Result<(), String> = match action {
            "delete" => state
                .db
                .delete_recipient(id)
                .map(|changed| {
                    if changed {
                        Ok(())
                    } else {
                        Err("收件人不存在".to_string())
                    }
                })
                .unwrap_or_else(|err| Err(format!("已在发送队列中或删除失败：{err}"))),
            "unsubscribe" => state
                .db
                .set_recipients_unsubscribed(&[id])
                .map(|_| Ok(()))
                .unwrap_or_else(|err| Err(err.to_string())),
            "add_group" => state
                .db
                .add_group_members(body.group_id, &[id])
                .map(|_| Ok(()))
                .unwrap_or_else(|err| Err(err.to_string())),
            "remove_group" => state
                .db
                .remove_group_members(body.group_id, &[id])
                .map(|_| Ok(()))
                .unwrap_or_else(|err| Err(err.to_string())),
            _ => return Err(ApiError::bad("invalid_action", "不支持的批量操作")),
        };
        match outcome {
            Ok(()) => {
                succeeded += 1;
                results.push(json!({ "id": id, "ok": true }));
            }
            Err(err) => {
                failed += 1;
                results.push(json!({ "id": id, "ok": false, "error": err }));
            }
        }
    }
    Ok(bulk_payload(succeeded, failed, results))
}

async fn bulk_templates(
    State(state): State<AppState>,
    Json(body): Json<BulkBody>,
) -> Result<Json<Value>, ApiError> {
    let ids = unique_ids(&body.ids);
    if ids.is_empty() {
        return Err(ApiError::bad("empty", "没有选择模板"));
    }
    let action = body.action.trim();

    let mut results = Vec::new();
    let mut succeeded = 0;
    let mut failed = 0;
    for id in ids {
        let outcome: Result<Value, String> = match action {
            "duplicate" => state
                .db
                .duplicate_template(id)
                .map_err(|err| err.to_string())
                .and_then(|group| {
                    group
                        .map(|template| json!({ "id": template.id, "name": template.name }))
                        .ok_or_else(|| "模板不存在".to_string())
                }),
            "delete" => state
                .db
                .delete_template(id)
                .map_err(|err| format!("被任务引用或删除失败：{err}"))
                .and_then(|changed| {
                    if changed {
                        Ok(json!({ "id": id }))
                    } else {
                        Err("模板不存在".to_string())
                    }
                }),
            _ => return Err(ApiError::bad("invalid_action", "不支持的批量操作")),
        };
        match outcome {
            Ok(extra) => {
                succeeded += 1;
                results.push(json!({ "id": id, "ok": true, "data": extra }));
            }
            Err(err) => {
                failed += 1;
                results.push(json!({ "id": id, "ok": false, "error": err }));
            }
        }
    }
    Ok(bulk_payload(succeeded, failed, results))
}

async fn bulk_campaigns(
    State(state): State<AppState>,
    Json(body): Json<BulkBody>,
) -> Result<Json<Value>, ApiError> {
    let ids = unique_ids(&body.ids);
    if ids.is_empty() {
        return Err(ApiError::bad("empty", "没有选择任务"));
    }
    let action = body.action.trim();

    let mut results = Vec::new();
    let mut succeeded = 0;
    let mut failed = 0;
    for id in ids {
        let outcome: Result<(), String> = match action {
            "start" | "resume" => start_campaign_by_id(&state, id)
                .await
                .map(|_| ())
                .map_err(|err| err.detail),
            "pause" => state
                .db
                .campaign(id)
                .map_err(|err| err.to_string())
                .and_then(|campaign| match campaign {
                    Some(c) if c.status == "running" => state
                        .db
                        .set_campaign_status(id, "paused")
                        .map_err(|err| err.to_string()),
                    Some(c) => Err(format!("状态 {} 不能暂停", c.status)),
                    None => Err("任务不存在".to_string()),
                }),
            "abort" => state
                .db
                .campaign(id)
                .map_err(|err| err.to_string())
                .and_then(|campaign| match campaign {
                    Some(c) if !matches!(c.status.as_str(), "done" | "aborted") => state
                        .db
                        .abort_queued_jobs(id)
                        .map_err(|err| err.to_string())
                        .and_then(|_| {
                            state
                                .db
                                .set_campaign_status(id, "aborted")
                                .map_err(|err| err.to_string())
                        }),
                    Some(_) => Err("任务已经结束".to_string()),
                    None => Err("任务不存在".to_string()),
                }),
            _ => return Err(ApiError::bad("invalid_action", "不支持的批量操作")),
        };
        match outcome {
            Ok(()) => {
                succeeded += 1;
                results.push(json!({ "id": id, "ok": true }));
            }
            Err(err) => {
                failed += 1;
                results.push(json!({ "id": id, "ok": false, "error": err }));
            }
        }
    }
    Ok(bulk_payload(succeeded, failed, results))
}

#[derive(Debug, Deserialize)]
struct JobQuery {
    limit: Option<i64>,
    offset: Option<i64>,
    status: Option<String>,
}

async fn list_jobs(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(query): Query<JobQuery>,
) -> Result<Json<Vec<JobDto>>, ApiError> {
    if state.db.campaign(id).map_err(ApiError::db)?.is_none() {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "任务不存在",
        ));
    }
    let limit = query.limit.unwrap_or(200).clamp(1, 500);
    let offset = query.offset.unwrap_or(0).max(0);
    let status = query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty() && *value != "all");
    if let Some(status) = status {
        if !matches!(status, "queued" | "sending" | "sent" | "failed" | "aborted") {
            return Err(ApiError::bad("invalid_status", "无效的任务状态筛选"));
        }
    }
    Ok(Json(
        state
            .db
            .list_jobs_filtered(id, status, limit, offset)
            .map_err(ApiError::db)?,
    ))
}

async fn get_campaign_job(
    State(state): State<AppState>,
    Path((campaign_id, job_id)): Path<(i64, i64)>,
) -> Result<Json<JobDetailDto>, ApiError> {
    state
        .db
        .job_detail(campaign_id, job_id)
        .map_err(ApiError::db)?
        .map(Json)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "队列项不存在"))
}

#[derive(Debug, Deserialize)]
struct JobPatchBody {
    subject: Option<String>,
    body: Option<String>,
}

async fn patch_campaign_job(
    State(state): State<AppState>,
    Path((campaign_id, job_id)): Path<(i64, i64)>,
    Json(patch): Json<JobPatchBody>,
) -> Result<Json<JobDetailDto>, ApiError> {
    let current = state
        .db
        .job_detail(campaign_id, job_id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "队列项不存在"))?;
    if current.job.status != "queued" {
        return Err(ApiError::bad(
            "invalid_status",
            "只有排队中的邮件可以编辑；已发送或失败的任务不能修改",
        ));
    }
    let subject = patch
        .subject
        .unwrap_or(current.job.subject.clone())
        .trim()
        .to_string();
    let body = patch.body.unwrap_or(current.body.clone());
    if subject.is_empty() {
        return Err(ApiError::bad("invalid_subject", "主题不能为空"));
    }
    if subject.chars().count() > 300 {
        return Err(ApiError::bad("invalid_subject", "主题不能超过 300 字"));
    }
    if body.trim().is_empty() {
        return Err(ApiError::bad("invalid_body", "正文不能为空"));
    }
    if body.chars().count() > 200_000 {
        return Err(ApiError::bad("invalid_body", "正文不能超过 20 万字"));
    }
    if !state
        .db
        .update_job_content(campaign_id, job_id, &subject, &body)
        .map_err(ApiError::db)?
    {
        return Err(ApiError::bad(
            "invalid_status",
            "队列项状态已变化，请刷新后重试",
        ));
    }
    state
        .db
        .job_detail(campaign_id, job_id)
        .map_err(ApiError::db)?
        .map(Json)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "队列项不存在"))
}

async fn list_coupon_rules(
    State(state): State<AppState>,
) -> Result<Json<Vec<coupons::CouponRule>>, ApiError> {
    Ok(Json(state.db.list_coupon_rules().map_err(ApiError::db)?))
}

async fn create_coupon_rule(
    State(state): State<AppState>,
    Json(input): Json<coupons::CouponRuleInput>,
) -> Result<Json<coupons::CouponRule>, ApiError> {
    coupons::validate_input(&input).map_err(|err| ApiError::bad("invalid_rule", err))?;
    let id = state.db.create_coupon_rule(&input).map_err(ApiError::db)?;
    state
        .db
        .coupon_rule(id)
        .map_err(ApiError::db)?
        .map(Json)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "规则不存在"))
}

async fn update_coupon_rule(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<coupons::CouponRuleInput>,
) -> Result<Json<coupons::CouponRule>, ApiError> {
    coupons::validate_input(&input).map_err(|err| ApiError::bad("invalid_rule", err))?;
    if !state
        .db
        .update_coupon_rule(id, &input)
        .map_err(ApiError::db)?
    {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "规则不存在",
        ));
    }
    state
        .db
        .coupon_rule(id)
        .map_err(ApiError::db)?
        .map(Json)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "规则不存在"))
}

async fn delete_coupon_rule(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if !state.db.delete_coupon_rule(id).map_err(ApiError::db)? {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "规则不存在",
        ));
    }
    Ok(Json(json!({ "ok": true })))
}

const MAX_SCHEDULER_CONCURRENCY: i64 = 20;

async fn get_scheduler_settings(
    State(state): State<AppState>,
) -> Result<Json<Value>, ApiError> {
    let concurrency = state
        .db
        .meta_get("scheduler_concurrency")
        .map_err(ApiError::db)?
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(4)
        .clamp(1, MAX_SCHEDULER_CONCURRENCY);
    Ok(Json(json!({
        "concurrency": concurrency,
        "max": MAX_SCHEDULER_CONCURRENCY,
    })))
}

#[derive(Debug, Deserialize)]
struct SchedulerSettingsBody {
    concurrency: i64,
}

async fn save_scheduler_settings(
    State(state): State<AppState>,
    Json(body): Json<SchedulerSettingsBody>,
) -> Result<Json<Value>, ApiError> {
    if !(1..=MAX_SCHEDULER_CONCURRENCY).contains(&body.concurrency) {
        return Err(ApiError::bad(
            "invalid_concurrency",
            format!("并发数必须在 1–{MAX_SCHEDULER_CONCURRENCY}"),
        ));
    }
    state
        .db
        .meta_set("scheduler_concurrency", &body.concurrency.to_string())
        .map_err(ApiError::db)?;
    Ok(Json(json!({
        "ok": true,
        "concurrency": body.concurrency,
        "max": MAX_SCHEDULER_CONCURRENCY,
    })))
}

#[derive(Debug, Deserialize)]
struct OpsSettingsBody {
    #[serde(default)]
    sample_interval_minutes: Option<i64>,
    #[serde(default)]
    force_probe_minutes: Option<i64>,
}

async fn ops_settings(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let interval = ops::sample_interval_minutes(&state);
    let force = ops::force_probe_minutes(&state);
    let last_sample_at = state
        .db
        .meta_get("ops_last_sample_at")
        .map_err(ApiError::db)?
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(0.0);
    let last_attempt_at = state
        .db
        .meta_get("ops_last_attempt_at")
        .map_err(ApiError::db)?
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(0.0);
    let last_error = state
        .db
        .meta_get("ops_last_error")
        .map_err(ApiError::db)?
        .unwrap_or_default();
    let last_report = state
        .db
        .meta_get("ops_last_sample_report")
        .map_err(ApiError::db)?
        .and_then(|value| serde_json::from_str::<Value>(&value).ok())
        .unwrap_or(Value::Null);
    let accounts = state.db.ops_accounts().map_err(ApiError::db)?;
    let wallets = state.db.ops_wallets().map_err(ApiError::db)?;
    let base_url = state
        .db
        .meta_get("sub2api_base_url")
        .map_err(ApiError::db)?
        .unwrap_or_default();
    let key_set = !state
        .db
        .meta_get("sub2api_admin_key")
        .map_err(ApiError::db)?
        .unwrap_or_default()
        .is_empty();
    Ok(Json(json!({
        "sample_interval_minutes": interval,
        "force_probe_minutes": force,
        "last_sample_at": last_sample_at,
        "last_attempt_at": last_attempt_at,
        "last_error": last_error,
        "last_report": last_report,
        "accounts": accounts.len(),
        "wallets": wallets.len(),
        "configured": !base_url.is_empty() && key_set,
    })))
}

async fn save_ops_settings(
    State(state): State<AppState>,
    Json(body): Json<OpsSettingsBody>,
) -> Result<Json<Value>, ApiError> {
    let mut interval = ops::sample_interval_minutes(&state);
    if let Some(value) = body.sample_interval_minutes {
        if !(1..=1440).contains(&value) {
            return Err(ApiError::bad(
                "invalid_interval",
                "采样间隔必须在 1–1440 分钟",
            ));
        }
        interval = ops::set_sample_interval(&state, value).map_err(ApiError::db)?;
    }
    let mut force = ops::force_probe_minutes(&state);
    if let Some(value) = body.force_probe_minutes {
        if !(0..=1440).contains(&value) {
            return Err(ApiError::bad(
                "invalid_force_probe",
                "主动刷新间隔必须在 0–1440 分钟",
            ));
        }
        force = ops::set_force_probe_minutes(&state, value).map_err(ApiError::db)?;
    }
    Ok(Json(json!({
        "ok": true,
        "sample_interval_minutes": interval,
        "force_probe_minutes": force,
    })))
}

async fn sample_ops(State(state): State<AppState>) -> Result<Json<ops::OpsSampleReport>, ApiError> {
    ops::sample(&state)
        .await
        .map(Json)
        .map_err(|err| ApiError::bad("ops_sample_failed", err))
}

#[derive(Debug, Deserialize)]
struct OpsQuery {
    from: Option<String>,
    to: Option<String>,
    #[serde(default)]
    platform: String,
    #[serde(default)]
    account_id: i64,
    #[serde(default)]
    include_unknown: bool,
}

fn valid_date(value: &str) -> bool {
    chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").is_ok()
}

async fn ops_report(
    State(state): State<AppState>,
    Query(query): Query<OpsQuery>,
) -> Result<Json<ops::OpsReport>, ApiError> {
    let today = ops::today_string();
    let from = query.from.unwrap_or_else(|| today.clone());
    let to = query.to.unwrap_or_else(|| today.clone());
    if !valid_date(&from) || !valid_date(&to) {
        return Err(ApiError::bad("invalid_date", "日期必须是 YYYY-MM-DD"));
    }
    if from > to {
        return Err(ApiError::bad("invalid_date", "开始日期不能晚于结束日期"));
    }
    ops::report(
        &state,
        &from,
        &to,
        query.platform.trim(),
        query.account_id,
        query.include_unknown,
    )
    .map(Json)
    .map_err(|err| ApiError::bad("ops_report_failed", err))
}

#[derive(Debug, Deserialize)]
struct ManualCostBody {
    account_id: i64,
    date: String,
    cost: f64,
    #[serde(default)]
    note: String,
}

async fn set_manual_cost(
    State(state): State<AppState>,
    Json(body): Json<ManualCostBody>,
) -> Result<Json<Value>, ApiError> {
    if !valid_date(&body.date) {
        return Err(ApiError::bad("invalid_date", "日期必须是 YYYY-MM-DD"));
    }
    if !body.cost.is_finite() || body.cost < 0.0 {
        return Err(ApiError::bad("invalid_cost", "成本不能为负数"));
    }
    if !state
        .db
        .ops_accounts()
        .map_err(ApiError::db)?
        .iter()
        .any(|account| account.account_id == body.account_id)
    {
        return Err(ApiError::bad("invalid_account", "账号不存在，请先采样"));
    }
    state
        .db
        .ops_set_manual_cost(body.account_id, &body.date, body.cost, body.note.trim())
        .map_err(ApiError::db)?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Debug, Deserialize)]
struct ManualCostQuery {
    account_id: i64,
    date: String,
}

async fn merge_ops_wallets(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let target = body
        .get("target_wallet_key")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let source = body
        .get("source_wallet_key")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if target.is_empty() || source.is_empty() || target == source {
        return Err(ApiError::bad(
            "invalid_wallet",
            "需要两个不同的钱包 key",
        ));
    }
    ops::merge_wallets(&state, &target, &source).map_err(|err| ApiError::bad("ops_merge_failed", err))?;
    Ok(Json(json!({ "ok": true })))
}

async fn split_ops_wallet(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let account_id = body
        .get("account_id")
        .and_then(|value| value.as_i64())
        .unwrap_or(0);
    if account_id <= 0 {
        return Err(ApiError::bad("invalid_account", "缺少账号 ID"));
    }
    let key = ops::split_account(&state, account_id)
        .map_err(|err| ApiError::bad("ops_split_failed", err))?;
    Ok(Json(json!({ "ok": true, "wallet_key": key })))
}

async fn delete_manual_cost(
    State(state): State<AppState>,
    Query(query): Query<ManualCostQuery>,
) -> Result<Json<Value>, ApiError> {
    state
        .db
        .ops_delete_manual_cost(query.account_id, &query.date)
        .map_err(ApiError::db)?;
    Ok(Json(json!({ "ok": true })))
}

const MAX_ATTACHMENT_BYTES: u64 = 10 * 1024 * 1024;const MAX_ATTACHMENT_TOTAL_BYTES: u64 = 15 * 1024 * 1024;
const MAX_ATTACHMENTS: usize = 5;

const BLOCKED_ATTACHMENT_EXTENSIONS: [&str; 20] = [
    "exe", "bat", "cmd", "com", "scr", "pif", "msi", "js", "jse", "vbs", "vbe", "ps1",
    "jar", "dll", "lnk", "hta", "reg", "svg", "html", "htm",
];

fn attachment_mime(filename: &str) -> &'static str {
    let ext = std::path::Path::new(filename)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "zip" => "application/zip",
        "rar" => "application/vnd.rar",
        "7z" => "application/x-7z-compressed",
        "mp4" => "video/mp4",
        "mp3" => "audio/mpeg",
        _ => "application/octet-stream",
    }
}

fn sanitize_attachment_name(raw: &str) -> Result<(String, &'static str), ApiError> {
    let base = std::path::Path::new(raw)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .trim();
    if base.is_empty() {
        return Err(ApiError::bad("invalid_attachment", "附件文件名不能为空"));
    }
    let safe: String = base
        .chars()
        .map(|ch| {
            if ch.is_control() || "<>:\"/\\|?*".contains(ch) {
                '_'
            } else {
                ch
            }
        })
        .collect();
    if safe.chars().count() > 120 {
        return Err(ApiError::bad(
            "invalid_attachment",
            "附件文件名不能超过 120 个字符",
        ));
    }
    let ext = std::path::Path::new(&safe)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if BLOCKED_ATTACHMENT_EXTENSIONS.contains(&ext.as_str()) {
        return Err(ApiError::bad(
            "blocked_attachment",
            format!("不允许发送 .{ext} 类型附件"),
        ));
    }
    Ok((safe.clone(), attachment_mime(&safe)))
}

fn inline_cid(filename: &str) -> String {
    let stem = std::path::Path::new(filename)
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("image")
        .to_ascii_lowercase();
    let cleaned: String = stem
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
        .collect();
    let cleaned = cleaned.trim_matches('-');
    let prefix = if cleaned.is_empty() { "image" } else { cleaned };
    let short = &uuid::Uuid::new_v4().simple().to_string()[..8];
    format!("{prefix}-{short}")
}

#[derive(Debug, Deserialize)]
struct UploadAttachmentBody {
    filename: String,
    data: String,
    #[serde(default)]
    inline: bool,
}

async fn upload_attachment(
    State(state): State<AppState>,
    Json(body): Json<UploadAttachmentBody>,
) -> Result<Json<Value>, ApiError> {
    let raw_data = body
        .data
        .split_once("base64,")
        .map(|(_, value)| value)
        .unwrap_or(&body.data);
    let bytes = BASE64_STANDARD
        .decode(raw_data.trim())
        .map_err(|_| ApiError::bad("invalid_attachment", "附件内容不是有效的 base64"))?;
    if bytes.is_empty() {
        return Err(ApiError::bad("invalid_attachment", "附件内容为空"));
    }
    if bytes.len() as u64 > MAX_ATTACHMENT_BYTES {
        return Err(ApiError::bad(
            "attachment_too_large",
            "单个附件不能超过 10 MB",
        ));
    }
    let (filename, mime) = sanitize_attachment_name(&body.filename)?;
    if body.inline && !mime.starts_with("image/") {
        return Err(ApiError::bad(
            "invalid_inline_image",
            "正文图片必须是 png/jpg/gif/webp/bmp 等图片格式",
        ));
    }
    let cid = if body.inline {
        inline_cid(&filename)
    } else {
        String::new()
    };

    let root = state.db.data_dir().join("attachments");
    let target_dir = root.join(uuid::Uuid::new_v4().simple().to_string());
    std::fs::create_dir_all(&target_dir)
        .map_err(|err| ApiError::bad("attachment_write", format!("创建附件目录失败：{err}")))?;
    let path = target_dir.join(&filename);
    std::fs::write(&path, &bytes)
        .map_err(|err| ApiError::bad("attachment_write", format!("写入附件失败：{err}")))?;

    Ok(Json(json!({
        "path": path.to_string_lossy(),
        "filename": filename,
        "mime": mime,
        "size": bytes.len(),
        "inline": body.inline,
        "cid": cid,
    })))
}

fn prepare_campaign_attachments(
    state: &AppState,
    paths: &[String],
) -> Result<Vec<NewCampaignAttachment>, ApiError> {
    if paths.len() > MAX_ATTACHMENTS {
        return Err(ApiError::bad(
            "too_many_attachments",
            format!("最多添加 {MAX_ATTACHMENTS} 个附件"),
        ));
    }
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let root = state.db.data_dir().join("attachments");
    let root = std::fs::canonicalize(&root)
        .map_err(|_| ApiError::bad("attachment_missing", "附件目录不存在，请重新上传"))?;

    let mut result = Vec::new();
    let mut seen = Vec::new();
    let mut total = 0u64;
    for raw in paths {
        let canonical = std::fs::canonicalize(raw)
            .map_err(|_| ApiError::bad("attachment_missing", "附件不存在，请重新上传"))?;
        if !canonical.starts_with(&root) {
            return Err(ApiError::bad(
                "attachment_forbidden",
                "只能使用通过上传接口保存的附件",
            ));
        }
        if seen.contains(&canonical) {
            continue;
        }
        seen.push(canonical.clone());
        let metadata = std::fs::metadata(&canonical)
            .map_err(|_| ApiError::bad("attachment_missing", "附件不存在"))?;
        if !metadata.is_file() {
            return Err(ApiError::bad("attachment_invalid", "附件必须是文件"));
        }
        let size = metadata.len();
        if size > MAX_ATTACHMENT_BYTES {
            return Err(ApiError::bad(
                "attachment_too_large",
                "单个附件不能超过 10 MB",
            ));
        }
        total += size;
        if total > MAX_ATTACHMENT_TOTAL_BYTES {
            return Err(ApiError::bad(
                "attachment_total_too_large",
                "附件总大小不能超过 15 MB",
            ));
        }
        let filename = canonical
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("attachment")
            .to_string();
        let (filename, mime) = sanitize_attachment_name(&filename)?;
        result.push(NewCampaignAttachment {
            path: canonical.to_string_lossy().to_string(),
            filename,
            mime: mime.to_string(),
            size: size as i64,
            inline: false,
            cid: String::new(),
        });
    }
    Ok(result)
}

#[derive(Debug, Deserialize)]
struct InlineImageInput {
    path: String,
    cid: String,
}

fn prepare_inline_images(
    state: &AppState,
    images: &[InlineImageInput],
) -> Result<Vec<NewCampaignAttachment>, ApiError> {
    if images.len() > MAX_ATTACHMENTS {
        return Err(ApiError::bad(
            "too_many_inline_images",
            format!("最多添加 {MAX_ATTACHMENTS} 张正文图片"),
        ));
    }
    if images.is_empty() {
        return Ok(Vec::new());
    }
    let root = state.db.data_dir().join("attachments");
    let root = std::fs::canonicalize(&root)
        .map_err(|_| ApiError::bad("attachment_missing", "附件目录不存在，请重新上传"))?;
    let mut result = Vec::new();
    let mut seen_paths = Vec::new();
    let mut seen_cids: Vec<String> = Vec::new();
    let mut total = 0u64;
    for image in images {
        let canonical = std::fs::canonicalize(&image.path)
            .map_err(|_| ApiError::bad("attachment_missing", "正文图片不存在，请重新上传"))?;
        if !canonical.starts_with(&root) {
            return Err(ApiError::bad(
                "attachment_forbidden",
                "只能使用通过上传接口保存的图片",
            ));
        }
        if seen_paths.contains(&canonical) {
            continue;
        }
        seen_paths.push(canonical.clone());
        let metadata = std::fs::metadata(&canonical)
            .map_err(|_| ApiError::bad("attachment_missing", "正文图片不存在"))?;
        if !metadata.is_file() {
            return Err(ApiError::bad("attachment_invalid", "正文图片必须是文件"));
        }
        let size = metadata.len();
        if size > MAX_ATTACHMENT_BYTES {
            return Err(ApiError::bad(
                "attachment_too_large",
                "单张正文图片不能超过 10 MB",
            ));
        }
        total += size;
        if total > MAX_ATTACHMENT_TOTAL_BYTES {
            return Err(ApiError::bad(
                "attachment_total_too_large",
                "附件和正文图片总大小不能超过 15 MB",
            ));
        }
        let filename = canonical
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("image")
            .to_string();
        let (filename, mime) = sanitize_attachment_name(&filename)?;
        if !mime.starts_with("image/") {
            return Err(ApiError::bad(
                "invalid_inline_image",
                "正文图片必须是 png/jpg/gif/webp/bmp 等图片格式",
            ));
        }
        let cid = image.cid.trim().to_string();
        if cid.is_empty() || cid.len() > 100 {
            return Err(ApiError::bad("invalid_cid", "正文图片 CID 无效"));
        }
        if seen_cids.contains(&cid) {
            return Err(ApiError::bad("duplicate_cid", "正文图片 CID 不能重复"));
        }
        seen_cids.push(cid.clone());
        result.push(NewCampaignAttachment {
            path: canonical.to_string_lossy().to_string(),
            filename,
            mime: mime.to_string(),
            size: size as i64,
            inline: true,
            cid,
        });
    }
    Ok(result)
}

async fn campaign_stats(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<CampaignStats>, ApiError> {
    state
        .db
        .campaign_stats(id)
        .map_err(ApiError::db)?
        .map(Json)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "任务不存在"))
}

async fn campaign_stats_stream(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    if state.db.campaign(id).map_err(ApiError::db)?.is_none() {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "任务不存在",
        ));
    }
    let db = state.db.clone();
    let stream = async_stream::stream! {
        loop {
            tokio::time::sleep(Duration::from_millis(1000)).await;
            match db.campaign_stats(id) {
                Ok(Some(stats)) => {
                    let finished = matches!(stats.status.as_str(), "done" | "aborted");
                    let idle = stats.queued == 0 && stats.sending == 0;
                    if let Ok(payload) = serde_json::to_string(&stats) {
                        yield Ok(Event::default().event("stats").data(payload));
                    }
                    if finished && idle {
                        break;
                    }
                }
                _ => break,
            }
        }
    };
    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}

async fn check_campaign_sent(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if state.db.campaign(id).map_err(ApiError::db)?.is_none() {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "任务不存在",
        ));
    }
    let jobs = state
        .db
        .unverified_sent_jobs(id, 10)
        .map_err(ApiError::db)?;
    if jobs.is_empty() {
        return Ok(Json(json!({
            "ok": true,
            "checked": 0,
            "verified": 0,
            "missing": 0,
            "errors": [],
        })));
    }

    let mut verified = 0;
    let mut missing = 0;
    let mut checked = 0;
    let mut errors: Vec<Value> = Vec::new();

    for job in jobs {
        checked += 1;
        if job.message_id.is_empty() {
            missing += 1;
            continue;
        }
        let token = match state
            .tokens
            .get(
                &state.http,
                &state.db,
                job.sender_id,
                oauth::SCOPE_IMAP,
            )
            .await
        {
            Ok(token) => token,
            Err(TokenError::OAuth(err)) => {
                return Ok(Json(json!({
                    "ok": false,
                    "error": err.code().unwrap_or("imap_token_failed"),
                    "detail": err.detail(),
                    "checked": checked,
                    "verified": verified,
                    "missing": missing,
                    "errors": errors,
                })));
            }
            Err(err) => {
                return Err(ApiError::new(
                    StatusCode::BAD_GATEWAY,
                    "imap_token_failed",
                    err.to_string(),
                ))
            }
        };

        let email = job.sender_email.clone();
        let to = job.to_email.clone();
        let subject = job.subject.clone();
        let sent_at = job.sent_at;
        let outcome = tokio::task::spawn_blocking(move || {
            imap_check::check_sent(&email, &token, &to, &subject, sent_at)
        })
        .await
        .map_err(|err| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "worker_failed",
                err.to_string(),
            )
        })?;

        match outcome {
            Ok(true) => {
                state.db.mark_job_verified(job.id).map_err(ApiError::db)?;
                state
                    .db
                    .insert_event(
                        Some(job.id),
                        Some(job.sender_id),
                        "info",
                        "imap_verified",
                        &format!("message_id={}", job.message_id),
                    )
                    .map_err(ApiError::db)?;
                verified += 1;
            }
            Ok(false) => {
                state.db.mark_job_imap_attempt(job.id).map_err(ApiError::db)?;
                missing += 1;
                errors.push(json!({
                    "job_id": job.id,
                    "to": job.to_email,
                    "error": "Sent 文件夹里没找到匹配的收件人 + 主题",
                }));
            }
            Err(err) => {
                let _ = state.db.mark_job_imap_attempt(job.id);
                errors.push(json!({ "job_id": job.id, "to": job.to_email, "error": err }));
            }
        }
    }

    Ok(Json(json!({
        "ok": true,
        "checked": checked,
        "verified": verified,
        "missing": missing,
        "errors": errors,
    })))
}

async fn scan_bounces(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let sender = state
        .db
        .sender(id)
        .map_err(ApiError::db)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not_found", "账号不存在"))?;
    let token = match state
        .tokens
        .get(&state.http, &state.db, id, oauth::SCOPE_IMAP)
        .await
    {
        Ok(token) => token,
        Err(TokenError::OAuth(err)) => {
            return Ok(Json(json!({
                "ok": false,
                "error": err.code().unwrap_or("imap_token_failed"),
                "detail": err.detail(),
            })));
        }
        Err(err) => {
            return Err(ApiError::new(
                StatusCode::BAD_GATEWAY,
                "imap_token_failed",
                err.to_string(),
            ))
        }
    };

    let email = sender.email.clone();
    let hits = tokio::task::spawn_blocking(move || imap_check::scan_bounces(&email, &token))
        .await
        .map_err(|err| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "worker_failed",
                err.to_string(),
            )
        })?;

    match hits {
        Ok(list) => {
            let mut bounced = 0;
            for hit in &list {
                if state
                    .db
                    .mark_recipient_bounced(&hit.recipient)
                    .map_err(ApiError::db)?
                {
                    bounced += 1;
                }
            }
            let _ = state.db.insert_event(
                None,
                Some(id),
                "info",
                "bounce_scan",
                &format!("scanned={} bounced={bounced}", list.len()),
            );
            Ok(Json(json!({
                "ok": true,
                "scanned": list.len(),
                "bounced": bounced,
                "recipients": list.iter().map(|hit| &hit.recipient).collect::<Vec<_>>(),
            })))
        }
        Err(err) => Ok(Json(json!({
            "ok": false,
            "error": "imap_failed",
            "detail": err,
        }))),
    }
}

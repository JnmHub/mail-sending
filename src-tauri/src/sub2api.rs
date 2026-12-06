//! sub2api 管理员 API 对接（GET /api/v1/admin/users）。
//!
//! 认证：`x-api-key: <admin-api-key>`。
//! 拉取用户后本地缓存，评分与筛选在本地做，方便离线查看和导入收件人。

use chrono::DateTime;
use serde::{Deserialize, Serialize};

const PAGE_SIZE: i64 = 100;
const MAX_PAGES: i64 = 200;

#[derive(Debug, Clone, Serialize)]
pub struct ExternalCustomer {
    pub id: i64,
    pub source: String,
    pub external_id: i64,
    pub email: String,
    pub username: String,
    pub role: String,
    pub status: String,
    pub balance: f64,
    pub frozen_balance: f64,
    pub total_recharged: f64,
    pub current_concurrency: i64,
    pub last_active_at: f64,
    pub last_used_at: f64,
    pub created_at: f64,
    pub updated_at: f64,
    pub notes: String,
    pub synced_at: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CustomerFilter {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub last_active_before: f64,
    #[serde(default)]
    pub last_used_before: f64,
    #[serde(default)]
    pub created_from: f64,
    #[serde(default)]
    pub created_to: f64,
    #[serde(default)]
    pub min_score: Option<i32>,
    #[serde(default)]
    pub max_score: Option<i32>,
    #[serde(default)]
    pub sort_by: String,
    #[serde(default)]
    pub sort_order: String,
}

#[derive(Debug, Clone, Copy)]
pub struct Score {
    pub total: i32,
    pub segment: &'static str,
}

fn age_points(value: f64, now: f64, ranges: &[(f64, i32)], fallback: i32) -> i32 {
    if value <= 0.0 {
        return 0;
    }
    let days = (now - value).max(0.0) / 86_400.0;
    for (limit, points) in ranges {
        if days <= *limit {
            return *points;
        }
    }
    fallback
}

/// 评分公式（满分 100）：
/// 最后活跃 45 + 最后使用 30 + 创建时间 10 + 余额 5 + 充值 5 + 实时并发 5。
pub fn score(customer: &ExternalCustomer, now: f64) -> Score {
    if !customer.status.is_empty() && customer.status != "active" {
        return Score {
            total: 0,
            segment: "已停用",
        };
    }
    let active = age_points(
        customer.last_active_at,
        now,
        &[(3.0, 45), (7.0, 37), (30.0, 25), (90.0, 12), (180.0, 5)],
        0,
    );
    let used = age_points(
        customer.last_used_at,
        now,
        &[(3.0, 30), (7.0, 26), (30.0, 17), (90.0, 8)],
        0,
    );
    let created = if customer.created_at <= 0.0 {
        0
    } else {
        let days = (now - customer.created_at).max(0.0) / 86_400.0;
        if days <= 30.0 {
            10
        } else if days <= 90.0 {
            7
        } else if days <= 365.0 {
            4
        } else {
            2
        }
    };
    let mut total = active + used + created;
    if customer.balance > 0.0 {
        total += 5;
    }
    if customer.total_recharged > 0.0 {
        total += 5;
    }
    if customer.current_concurrency > 0 {
        total += 5;
    }
    let total = total.clamp(0, 100);
    let segment = match total {
        80..=100 => "高活跃",
        60..=79 => "活跃",
        40..=59 => "一般",
        20..=39 => "沉睡",
        _ => "流失",
    };
    Score { total, segment }
}

#[derive(Debug, Deserialize)]
struct Envelope {
    #[serde(default)]
    code: i64,
    #[serde(default)]
    message: String,
    data: Option<PageData>,
}

#[derive(Debug, Deserialize)]
struct PageData {
    #[serde(default)]
    items: Vec<serde_json::Value>,
    #[serde(default)]
    total: i64,
    #[serde(default)]
    pages: i64,
}

fn parse_time(value: Option<&serde_json::Value>) -> f64 {
    let Some(value) = value else {
        return 0.0;
    };
    if let Some(number) = value.as_f64() {
        return if number > 1_000_000_000_000.0 {
            number / 1000.0
        } else {
            number
        };
    }
    let Some(text) = value.as_str() else {
        return 0.0;
    };
    DateTime::parse_from_rfc3339(text)
        .map(|time| time.timestamp() as f64)
        .unwrap_or(0.0)
}

fn parse_number(value: Option<&serde_json::Value>) -> f64 {
    let Some(value) = value else {
        return 0.0;
    };
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
        .unwrap_or(0.0)
}

fn parse_string(value: Option<&serde_json::Value>) -> String {
    value
        .and_then(|item| item.as_str())
        .unwrap_or("")
        .trim()
        .to_string()
}

fn parse_user(value: &serde_json::Value, synced_at: f64) -> Option<ExternalCustomer> {
    let external_id = value.get("id")?.as_i64()?;
    let email = parse_string(value.get("email")).to_lowercase();
    if email.is_empty() {
        return None;
    }
    Some(ExternalCustomer {
        id: 0,
        source: "sub2api".to_string(),
        external_id,
        email,
        username: parse_string(value.get("username")),
        role: parse_string(value.get("role")),
        status: parse_string(value.get("status")),
        balance: parse_number(value.get("balance")),
        frozen_balance: parse_number(value.get("frozen_balance")),
        total_recharged: parse_number(value.get("total_recharged")),
        current_concurrency: value
            .get("current_concurrency")
            .and_then(|item| item.as_i64())
            .unwrap_or(0),
        last_active_at: parse_time(value.get("last_active_at")),
        last_used_at: parse_time(value.get("last_used_at")),
        created_at: parse_time(value.get("created_at")),
        updated_at: parse_time(value.get("updated_at")),
        notes: parse_string(value.get("notes")),
        synced_at,
    })
}

async fn fetch_page(
    http: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    page: i64,
) -> Result<PageData, String> {
    let url = format!(
        "{}/api/v1/admin/users?page={}&page_size={}&sort_by=created_at&sort_order=desc&include_subscriptions=false",
        base_url.trim_end_matches('/'),
        page,
        PAGE_SIZE
    );
    let response = http
        .get(&url)
        .header("x-api-key", api_key)
        .send()
        .await
        .map_err(|err| format!("请求 sub2api 失败：{err}"))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|err| format!("读取 sub2api 响应失败：{err}"))?;
    if !status.is_success() {
        let hint = match status.as_u16() {
            401 | 403 => "管理员 API Key 无效或无权限",
            404 => "接口不存在的，确认 Base URL 是否是 sub2api 部署地址",
            _ => "sub2api 返回错误",
        };
        return Err(format!(
            "{hint}（HTTP {}）：{}",
            status.as_u16(),
            body.chars().take(200).collect::<String>()
        ));
    }
    let envelope: Envelope =
        serde_json::from_str(&body).map_err(|err| format!("解析 sub2api 响应失败：{err}"))?;
    if envelope.code != 0 {
        return Err(format!(
            "sub2api 返回错误 {}：{}",
            envelope.code, envelope.message
        ));
    }
    envelope
        .data
        .ok_or_else(|| "sub2api 响应缺少 data".to_string())
}

#[derive(Debug, Clone)]
pub struct GeneratedCoupon {
    pub code: String,
    pub expires_at: f64,
}

#[derive(Debug, Deserialize)]
struct CodesEnvelope {
    #[serde(default)]
    code: i64,
    #[serde(default)]
    message: String,
    data: Option<Vec<serde_json::Value>>,
}

fn parse_generated(body: &str) -> Result<GeneratedCoupon, String> {
    let envelope: CodesEnvelope =
        serde_json::from_str(body).map_err(|err| format!("解析兑换码响应失败：{err}"))?;
    if envelope.code != 0 {
        return Err(format!(
            "sub2api 返回错误 {}：{}",
            envelope.code, envelope.message
        ));
    }
    let first = envelope
        .data
        .and_then(|items| items.into_iter().next())
        .ok_or_else(|| "sub2api 没有返回兑换码".to_string())?;
    let code = first
        .get("code")
        .and_then(|item| item.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if code.is_empty() {
        return Err("sub2api 返回的兑换码为空".to_string());
    }
    Ok(GeneratedCoupon {
        code,
        expires_at: parse_time(first.get("expires_at")),
    })
}

/// 生成一张未绑定的兑换码。`Idempotency-Key` 由调用方固定传入，
/// 保证邮件重试时不会重复创建优惠券。
#[allow(clippy::too_many_arguments)]
pub async fn generate_redeem_code(
    http: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    idempotency_key: &str,
    coupon_type: &str,
    value: f64,
    validity_days: i64,
    group_id: Option<i64>,
    expires_at: f64,
) -> Result<GeneratedCoupon, String> {
    let url = format!(
        "{}/api/v1/admin/redeem-codes/generate",
        base_url.trim_end_matches('/')
    );
    let mut payload = serde_json::json!({
        "count": 1,
        "type": coupon_type,
        "value": value,
    });
    if coupon_type == "subscription" {
        payload["group_id"] = serde_json::json!(group_id);
        payload["validity_days"] = serde_json::json!(validity_days);
    }
    if expires_at > 0.0 {
        if let Some(time) = chrono::DateTime::from_timestamp(expires_at as i64, 0) {
            payload["expires_at"] = serde_json::json!(time.to_rfc3339());
        }
    }
    let response = http
        .post(&url)
        .header("x-api-key", api_key)
        .header("Idempotency-Key", idempotency_key)
        .json(&payload)
        .send()
        .await
        .map_err(|err| format!("请求 sub2api 创建兑换码失败：{err}"))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|err| format!("读取 sub2api 响应失败：{err}"))?;
    if !status.is_success() {
        let hint = match status.as_u16() {
            401 | 403 => "管理员 API Key 无效或无权限",
            404 => "兑换码接口不存在，确认 sub2api 版本",
            400 => "兑换码参数被拒绝",
            _ => "sub2api 返回错误",
        };
        return Err(format!(
            "{hint}（HTTP {}）：{}",
            status.as_u16(),
            body.chars().take(200).collect::<String>()
        ));
    }
    parse_generated(&body)
}

/// 测试连接，返回用户总数。
pub async fn test_connection(    http: &reqwest::Client,
    base_url: &str,
    api_key: &str,
) -> Result<i64, String> {
    let page = fetch_page(http, base_url, api_key, 1).await?;
    Ok(page.total)
}

/// 全量拉取（最多 200 页 / 2 万用户）。
pub async fn fetch_all(
    http: &reqwest::Client,
    base_url: &str,
    api_key: &str,
) -> Result<(Vec<ExternalCustomer>, bool), String> {
    let now = crate::db::now();
    let first = fetch_page(http, base_url, api_key, 1).await?;
    let pages = first.pages.max(1).min(MAX_PAGES);
    let mut users = Vec::new();
    let mut truncated = first.pages > MAX_PAGES;
    let mut push_page = |page: PageData| {
        for item in page.items {
            if let Some(user) = parse_user(&item, now) {
                users.push(user);
            }
        }
    };
    push_page(first);
    for page in 2..=pages {
        let data = fetch_page(http, base_url, api_key, page).await?;
        if data.items.is_empty() {
            break;
        }
        push_page(data);
    }
    if users.len() as i64 >= MAX_PAGES * PAGE_SIZE {
        truncated = true;
    }
    Ok((users, truncated))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn customer() -> ExternalCustomer {
        ExternalCustomer {
            id: 0,
            source: "sub2api".into(),
            external_id: 1,
            email: "a@b.com".into(),
            username: "a".into(),
            role: "user".into(),
            status: "active".into(),
            balance: 10.0,
            frozen_balance: 0.0,
            total_recharged: 20.0,
            current_concurrency: 1,
            last_active_at: 0.0,
            last_used_at: 0.0,
            created_at: 0.0,
            updated_at: 0.0,
            notes: String::new(),
            synced_at: 0.0,
        }
    }

    #[test]
    fn scores_recent_active_user() {
        let now = 1_800_000_000.0;
        let mut user = customer();
        user.last_active_at = now - 2.0 * 86_400.0;
        user.last_used_at = now - 1.0 * 86_400.0;
        user.created_at = now - 10.0 * 86_400.0;
        let score = score(&user, now);
        assert_eq!(score.total, 100);
        assert_eq!(score.segment, "高活跃");
    }

    #[test]
    fn scores_dormant_and_disabled() {
        let now = 1_800_000_000.0;
        let mut user = customer();
        user.last_active_at = now - 200.0 * 86_400.0;
        user.last_used_at = now - 200.0 * 86_400.0;
        user.created_at = now - 400.0 * 86_400.0;
        user.balance = 0.0;
        user.total_recharged = 0.0;
        user.current_concurrency = 0;
        let result = score(&user, now);
        assert!(result.total < 20);
        assert_eq!(result.segment, "流失");

        user.status = "disabled".into();
        assert_eq!(score(&user, now).total, 0);
    }

    #[test]
    fn parses_admin_user_payload() {
        let value = serde_json::json!({
            "id": 42,
            "email": "User@Example.com",
            "username": "u",
            "role": "user",
            "status": "active",
            "balance": 3.5,
            "last_active_at": "2026-12-01T10:00:00Z",
            "created_at": "2026-01-01T00:00:00Z"
        });
        let user = parse_user(&value, 100.0).unwrap();
        assert_eq!(user.external_id, 42);
        assert_eq!(user.email, "user@example.com");
        assert!(user.last_active_at > 0.0);
    }
}

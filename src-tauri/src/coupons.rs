//! 优惠券规则：按客户活跃度、余额、注册/活跃时间匹配发券动作。
//!
//! 规则只在生成队列时匹配并快照到 job；真正的兑换码在发信前由
//! `sub2api::generate_redeem_code` 创建，失败则重试且不发送不带券的邮件。

use crate::{
    sub2api::{score, ExternalCustomer},
};
use serde::{Deserialize, Serialize};

pub const COUPON_TYPES: [&str; 4] = ["balance", "concurrency", "subscription", "invitation"];

#[derive(Debug, Clone, Serialize)]
pub struct CouponRule {
    pub id: i64,
    pub name: String,
    pub enabled: bool,
    pub priority: i64,
    pub min_score: i64,
    pub max_score: i64,
    pub min_balance: f64,
    pub max_balance: f64,
    pub min_recharged: f64,
    pub max_recharged: f64,
    pub active_days_min: i64,
    pub active_days_max: i64,
    pub created_days_min: i64,
    pub created_days_max: i64,
    pub require_active: bool,
    pub coupon_type: String,
    pub value: f64,
    pub validity_days: i64,
    pub group_id: Option<i64>,
    pub expires_in_days: i64,
    pub message: String,
    pub created_at: f64,
    pub updated_at: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CouponRuleInput {
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub priority: i64,
    #[serde(default)]
    pub min_score: i64,
    #[serde(default = "default_max_score")]
    pub max_score: i64,
    #[serde(default)]
    pub min_balance: f64,
    #[serde(default)]
    pub max_balance: f64,
    #[serde(default)]
    pub min_recharged: f64,
    #[serde(default)]
    pub max_recharged: f64,
    #[serde(default)]
    pub active_days_min: i64,
    #[serde(default)]
    pub active_days_max: i64,
    #[serde(default)]
    pub created_days_min: i64,
    #[serde(default)]
    pub created_days_max: i64,
    #[serde(default = "default_true")]
    pub require_active: bool,
    pub coupon_type: String,
    #[serde(default)]
    pub value: f64,
    #[serde(default)]
    pub validity_days: i64,
    #[serde(default)]
    pub group_id: Option<i64>,
    #[serde(default)]
    pub expires_in_days: i64,
    #[serde(default)]
    pub message: String,
}

fn default_true() -> bool {
    true
}

fn default_max_score() -> i64 {
    100
}

pub fn validate_input(input: &CouponRuleInput) -> Result<(), String> {
    if input.name.trim().is_empty() {
        return Err("规则名称不能为空".to_string());
    }
    if !COUPON_TYPES.contains(&input.coupon_type.as_str()) {
        return Err("优惠券类型只能是 balance / concurrency / subscription / invitation".to_string());
    }
    if !(0..=100).contains(&input.min_score) || !(0..=100).contains(&input.max_score) {
        return Err("评分必须在 0–100".to_string());
    }
    if input.min_score > input.max_score {
        return Err("最低评分不能高于最高评分".to_string());
    }
    for (label, min, max) in [
        ("余额", input.min_balance, input.max_balance),
        ("累计充值", input.min_recharged, input.max_recharged),
        ("未活跃天数", input.active_days_min as f64, input.active_days_max as f64),
        ("注册天数", input.created_days_min as f64, input.created_days_max as f64),
    ] {
        if min < 0.0 || max < 0.0 {
            return Err(format!("{label}条件不能为负数"));
        }
        if max > 0.0 && min > max {
            return Err(format!("{label}下限不能高于上限"));
        }
    }
    if input.value < 0.0 {
        return Err("优惠券面额不能为负数".to_string());
    }
    if input.expires_in_days < 0 || input.expires_in_days > 3650 {
        return Err("兑换码有效期必须在 0–3650 天".to_string());
    }
    if input.coupon_type == "subscription" {
        if input.group_id.unwrap_or(0) <= 0 {
            return Err("订阅兑换码必须填写分组 ID".to_string());
        }
        if input.validity_days <= 0 {
            return Err("订阅兑换码必须填写有效天数".to_string());
        }
    } else if input.value <= 0.0 {
        return Err("余额/并发/邀请类优惠券面额必须大于 0".to_string());
    }
    if matches!(input.coupon_type.as_str(), "concurrency" | "invitation")
        && (input.value.fract() - 0.0).abs() > f64::EPSILON
    {
        return Err("并发/邀请额度必须是整数".to_string());
    }
    Ok(())
}

pub fn type_text(coupon_type: &str) -> &'static str {
    match coupon_type {
        "balance" => "余额",
        "concurrency" => "并发额度",
        "subscription" => "订阅",
        "invitation" => "邀请额度",
        _ => "优惠券",
    }
}

pub fn unit_text(coupon_type: &str) -> &'static str {
    match coupon_type {
        "balance" => "元",
        "concurrency" => "点",
        "subscription" => "天",
        "invitation" => "个",
        _ => "",
    }
}

/// 券面展示值：订阅显示有效天数，其余显示面额（整数去掉 .00）。
pub fn value_text(rule: &CouponRule) -> String {
    let value = if rule.coupon_type == "subscription" {
        rule.validity_days as f64
    } else {
        rule.value
    };
    if (value.fract() - 0.0).abs() < f64::EPSILON {
        format!("{value:.0}")
    } else {
        format!("{value:.2}")
    }
}

pub fn expires_at(rule: &CouponRule, now: f64) -> f64 {
    if rule.expires_in_days > 0 {
        now + rule.expires_in_days as f64 * 86_400.0
    } else {
        0.0
    }
}

pub fn format_expiry(expires_at: f64) -> String {
    if expires_at <= 0.0 {
        return "长期有效".to_string();
    }
    chrono::DateTime::from_timestamp(expires_at as i64, 0)
        .map(|time| {
            time.with_timezone(&chrono::Local)
                .format("%Y-%m-%d")
                .to_string()
        })
        .unwrap_or_else(|| "长期有效".to_string())
}

fn days_since(at: f64, now: f64) -> i64 {
    if at <= 0.0 {
        // 从未发生，按很久以前处理，便于“N 天未活跃”规则命中。
        1_000_000
    } else {
        ((now - at).max(0.0) / 86_400.0) as i64
    }
}

#[derive(Debug, Clone)]
pub struct RuleMatch {
    pub rule: CouponRule,
    pub score: i64,
    pub segment: &'static str,
    pub active_days: i64,
    pub created_days: i64,
}

pub fn matches(rule: &CouponRule, customer: &ExternalCustomer, now: f64) -> Option<RuleMatch> {
    if !rule.enabled {
        return None;
    }
    if rule.require_active
        && !customer.status.is_empty()
        && customer.status != "active"
    {
        return None;
    }
    let scored = score(customer, now);
    let total = scored.total as i64;
    if total < rule.min_score || total > rule.max_score {
        return None;
    }
    if customer.balance < rule.min_balance {
        return None;
    }
    if rule.max_balance > 0.0 && customer.balance > rule.max_balance {
        return None;
    }
    if customer.total_recharged < rule.min_recharged {
        return None;
    }
    if rule.max_recharged > 0.0 && customer.total_recharged > rule.max_recharged {
        return None;
    }
    let active_days = days_since(customer.last_active_at, now);
    if rule.active_days_min > 0 && active_days < rule.active_days_min {
        return None;
    }
    if rule.active_days_max > 0 && active_days > rule.active_days_max {
        return None;
    }
    let created_days = days_since(customer.created_at, now);
    if rule.created_days_min > 0 && created_days < rule.created_days_min {
        return None;
    }
    if rule.created_days_max > 0 && created_days > rule.created_days_max {
        return None;
    }
    Some(RuleMatch {
        rule: rule.clone(),
        score: total,
        segment: scored.segment,
        active_days,
        created_days,
    })
}

pub fn pick<'a>(
    rules: &'a [CouponRule],
    customer: &ExternalCustomer,
    now: f64,
) -> Option<RuleMatch> {
    rules
        .iter()
        .filter(|rule| rule.enabled)
        .filter_map(|rule| matches(rule, customer, now))
        .next()
}

/// 默认自动文案；规则填写了 `message` 时由调用方渲染覆盖。
pub fn default_message(segment: &str, coupon_type: &str, value: &str) -> String {
    let unit = unit_text(coupon_type);
    let benefit = match coupon_type {
        "subscription" => format!("{value} 天订阅"),
        _ => format!("{value} {unit}{}", type_text(coupon_type)),
    };
    let prefix = match segment {
        "高活跃" => "感谢你一直以来的活跃支持。",
        "活跃" => "感谢你的持续使用。",
        "一般" => "感谢你一直关注我们。",
        "沉睡" => "好久不见，我们一直记得你。",
        _ => "我们很想念你，也很感谢你曾经的陪伴。",
    };
    format!("{prefix}我们为你的账户准备了一份{benefit}兑换码，兑换后即可使用。")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn customer() -> ExternalCustomer {
        ExternalCustomer {
            id: 1,
            source: "sub2api".into(),
            external_id: 42,
            email: "a@b.com".into(),
            username: "a".into(),
            role: "user".into(),
            status: "active".into(),
            balance: 10.0,
            frozen_balance: 0.0,
            total_recharged: 20.0,
            current_concurrency: 0,
            last_active_at: 0.0,
            last_used_at: 0.0,
            created_at: 0.0,
            updated_at: 0.0,
            notes: String::new(),
            synced_at: 0.0,
        }
    }

    fn rule() -> CouponRule {
        CouponRule {
            id: 1,
            name: "高活跃".into(),
            enabled: true,
            priority: 100,
            min_score: 60,
            max_score: 100,
            min_balance: 0.0,
            max_balance: 0.0,
            min_recharged: 0.0,
            max_recharged: 0.0,
            active_days_min: 0,
            active_days_max: 0,
            created_days_min: 0,
            created_days_max: 0,
            require_active: true,
            coupon_type: "balance".into(),
            value: 10.0,
            validity_days: 0,
            group_id: None,
            expires_in_days: 30,
            message: String::new(),
            created_at: 0.0,
            updated_at: 0.0,
        }
    }

    #[test]
    fn matches_score_and_activity_window() {
        let now = 1_800_000_000.0;
        let mut user = customer();
        user.last_active_at = now - 5.0 * 86_400.0;
        user.last_used_at = now - 1.0 * 86_400.0;
        user.created_at = now - 100.0 * 86_400.0;
        let mut high = rule();
        high.min_score = 60;
        assert!(matches(&high, &user, now).is_some());

        high.min_score = 99;
        assert!(matches(&high, &user, now).is_none());

        let mut dormant = rule();
        dormant.active_days_min = 30;
        assert!(matches(&dormant, &user, now).is_none());
    }

    #[test]
    fn respects_balance_and_disabled_status() {
        let now = 1_800_000_000.0;
        let mut user = customer();
        user.last_active_at = now;
        user.balance = 30.0;
        let mut low_balance = rule();
        low_balance.max_balance = 20.0;
        assert!(matches(&low_balance, &user, now).is_none());

        user.status = "disabled".into();
        assert!(matches(&rule(), &user, now).is_none());
        let mut allow_disabled = rule();
        allow_disabled.require_active = false;
        allow_disabled.min_score = 0;
        assert!(matches(&allow_disabled, &user, now).is_some());
    }

    #[test]
    fn formats_values_and_messages() {
        let mut rule = rule();
        rule.value = 10.0;
        assert_eq!(value_text(&rule), "10");
        rule.coupon_type = "subscription".into();
        rule.validity_days = 30;
        assert_eq!(value_text(&rule), "30");
        assert!(default_message("沉睡", "balance", "10").contains("10 元"));
    }
}

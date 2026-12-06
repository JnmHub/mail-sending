//! 模板变量、校验与渲染（规范 §16.2 / §16.5）。
//!
//! 变量白名单是固定集合；未知 `{{x}}` 在保存时就报错，避免发出去带字面量。
//! 优惠券相关变量在生成队列时快照，`coupon_code` 留到发信前再替换。

use chrono::Local;

pub const ALLOWED_VARS: [&str; 15] = [
    "email",
    "name",
    "sender_name",
    "date",
    "coupon_code",
    "coupon_value",
    "coupon_type",
    "coupon_expires",
    "auto_message",
    "score",
    "segment",
    "balance",
    "recharged",
    "last_active_days",
    "created_days",
];

#[derive(Debug, Clone)]
pub struct RenderData {
    pub email: String,
    pub name: String,
    pub sender_name: String,
    pub date: String,
    pub coupon_code: String,
    pub coupon_value: String,
    pub coupon_type: String,
    pub coupon_expires: String,
    pub auto_message: String,
    pub score: i32,
    pub segment: String,
    pub balance: String,
    pub recharged: String,
    pub last_active_days: i64,
    pub created_days: i64,
}

impl RenderData {
    pub fn new(email: &str, name: &str, sender_name: &str) -> Self {
        let fallback = email.split('@').next().unwrap_or(email).to_string();
        Self {
            email: email.to_string(),
            name: if name.trim().is_empty() {
                fallback
            } else {
                name.trim().to_string()
            },
            sender_name: sender_name.to_string(),
            date: Local::now().format("%Y-%m-%d").to_string(),
            coupon_code: String::new(),
            coupon_value: String::new(),
            coupon_type: String::new(),
            coupon_expires: String::new(),
            auto_message: String::new(),
            score: 0,
            segment: String::new(),
            balance: "0.00".to_string(),
            recharged: "0.00".to_string(),
            last_active_days: 0,
            created_days: 0,
        }
    }
}

/// 提取模板里出现的变量名（去重、保持出现顺序）。
pub fn extract_variables(text: &str) -> Result<Vec<String>, String> {
    let mut vars = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            return Err("模板里有未闭合的 {{ 变量".to_string());
        };
        let key = after[..end].trim();
        if key.is_empty() {
            return Err("模板里有空的 {{ }} 变量".to_string());
        }
        if !vars.iter().any(|item| item == key) {
            vars.push(key.to_string());
        }
        rest = &after[end + 2..];
    }
    Ok(vars)
}

/// 校验模板并返回 `variables` 字段（逗号分隔）。
pub fn validate(
    name: &str,
    display_name: &str,
    format: &str,
    subject: &str,
    body: &str,
) -> Result<String, String> {
    if name.trim().is_empty() {
        return Err("模板名称不能为空".to_string());
    }
    if display_name.trim().is_empty() {
        return Err("发件人显示名不能为空（规范 §6.1）".to_string());
    }
    if !matches!(format, "text" | "html") {
        return Err("格式只能是 text 或 html".to_string());
    }
    if subject.trim().is_empty() {
        return Err("主题不能为空".to_string());
    }
    if body.trim().is_empty() {
        return Err("正文不能为空".to_string());
    }
    if subject.chars().count() > 300 {
        return Err("主题不能超过 300 字".to_string());
    }
    if body.chars().count() > 200_000 {
        return Err("正文不能超过 20 万字".to_string());
    }

    let mut vars = extract_variables(subject)?;
    for key in extract_variables(body)? {
        if !vars.iter().any(|item| item == &key) {
            vars.push(key);
        }
    }
    let unknown: Vec<&str> = vars
        .iter()
        .map(String::as_str)
        .filter(|key| !ALLOWED_VARS.contains(key))
        .collect();
    if !unknown.is_empty() {
        return Err(format!(
            "未知变量：{}；只支持 {}",
            unknown.join(", "),
            ALLOWED_VARS.join(", ")
        ));
    }

    Ok(vars.join(","))
}

pub fn render(text: &str, data: &RenderData) -> String {
    let rendered = text
        .replace("{{email}}", &data.email)
        .replace("{{name}}", &data.name)
        .replace("{{sender_name}}", &data.sender_name)
        .replace("{{date}}", &data.date)
        .replace("{{coupon_value}}", &data.coupon_value)
        .replace("{{coupon_type}}", &data.coupon_type)
        .replace("{{auto_message}}", &data.auto_message)
        .replace("{{score}}", &data.score.to_string())
        .replace("{{segment}}", &data.segment)
        .replace("{{balance}}", &data.balance)
        .replace("{{recharged}}", &data.recharged)
        .replace("{{last_active_days}}", &data.last_active_days.to_string())
        .replace("{{created_days}}", &data.created_days.to_string());
    let rendered = if data.coupon_expires.is_empty() {
        rendered
    } else {
        rendered.replace("{{coupon_expires}}", &data.coupon_expires)
    };
    if data.coupon_code.is_empty() {
        rendered
    } else {
        rendered.replace("{{coupon_code}}", &data.coupon_code)
    }
}

/// 发信前替换兑换码；`coupon_code` 为空时保留占位符，避免静默发出空券。
pub fn apply_coupon(text: &str, code: &str, expires: &str) -> String {
    if code.is_empty() {
        return text.to_string();
    }
    let rendered = text.replace("{{coupon_code}}", code);
    if expires.is_empty() {
        rendered
    } else {
        rendered.replace("{{coupon_expires}}", expires)
    }
}

/// 极简 HTML→纯文本，用于 HTML 模板的强制降级（§16.1）。
/// 不追求完美，只保证客户端能看到可读文字。
pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    let mut skip_until: Option<&str> = None;

    while let Some(open) = rest.find('<') {
        if skip_until.is_none() {
            out.push_str(&rest[..open]);
        }
        let after = &rest[open..];
        let Some(close) = after.find('>') else {
            if skip_until.is_none() {
                out.push_str(after);
            }
            rest = "";
            break;
        };
        let tag = &after[1..close];
        let lower = tag.trim().to_ascii_lowercase();

        if let Some(end_tag) = skip_until {
            if lower.starts_with('/') && lower[1..].starts_with(end_tag) {
                skip_until = None;
            }
            rest = &after[close + 1..];
            continue;
        }
        if lower.starts_with("script") {
            skip_until = Some("script");
        } else if lower.starts_with("style") {
            skip_until = Some("style");
        } else if lower.starts_with("br")
            || lower.starts_with("/p")
            || lower.starts_with("/div")
            || lower.starts_with("/li")
            || lower.starts_with("/tr")
            || lower.starts_with("/h")
        {
            out.push('\n');
        }
        rest = &after[close + 1..];
    }
    if skip_until.is_none() {
        out.push_str(rest);
    }

    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");

    decoded
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_and_rejects_unknown_variables() {
        let vars = extract_variables("你好 {{name}}，{{email}} / {{name}}").unwrap();
        assert_eq!(vars, vec!["name", "email"]);
        assert!(extract_variables("{{oops").is_err());
        let result = validate("t", "团队", "text", "主题 {{unknown}}", "正文");
        assert!(result.unwrap_err().contains("未知变量"));
    }

    #[test]
    fn renders_fallbacks_for_empty_name() {
        let data = RenderData::new("a@b.com", "", "团队");
        assert_eq!(data.name, "a");
        assert_eq!(
            render("{{name}} <{{email}}> {{sender_name}}", &data),
            "a <a@b.com> 团队"
        );
    }

    #[test]
    fn html_to_text_strips_scripts_and_keeps_lines() {
        let text = html_to_text("<style>p{}</style><p>你好<br>世界</p><script>x()</script>");
        assert_eq!(text, "你好\n世界", "actual: {text:?}");
    }

    #[test]
    fn rejects_missing_display_name_and_bad_format() {
        assert!(validate("t", " ", "text", "s", "b").is_err());
        assert!(validate("t", "团队", "markdown", "s", "b").is_err());
    }

    #[test]
    fn defers_coupon_placeholders_until_send() {
        let mut data = RenderData::new("a@b.com", "A", "团队");
        data.coupon_value = "10".into();
        data.auto_message = "你好".into();
        let text = render("券 {{coupon_code}} / {{coupon_value}} / {{coupon_expires}}", &data);
        assert_eq!(text, "券 {{coupon_code}} / 10 / {{coupon_expires}}");

        let sent = apply_coupon(&text, "CODE-1", "2027-01-05");
        assert_eq!(sent, "券 CODE-1 / 10 / 2027-01-05");
        assert!(validate("t", "团队", "text", "{{coupon_code}}", "{{auto_message}}").is_ok());
    }
}

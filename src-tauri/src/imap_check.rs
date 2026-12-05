//! IMAP 核对（规范 §4）：用 XOAUTH2 连接 `outlook.office365.com:993`，
//! 在 `Sent` 里按收件人 + 日期搜索，确认 `Message-ID` 已存档；
//! 同时在 `INBOX` 里扫退信通知，把命中地址标记为 `bounced`。
//!
//! 已知坑：中文 SUBJECT 不能搜（规范 §4.1），所以只按 TO/SINCE 和英文退信主题搜；
//! 微软 IMAP 偶发断连，整体重试一次。

use crate::recipients::is_valid_email;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use chrono::{Duration as ChronoDuration, Local, TimeZone};
use imap::{Authenticator, Session};
use native_tls::{TlsConnector, TlsStream};
use std::collections::HashSet;
use std::net::TcpStream;

pub const IMAP_HOST: &str = "outlook.office365.com";
pub const IMAP_PORT: u16 = 993;

struct XOAuth2 {
    user: String,
    token: String,
}

impl Authenticator for XOAuth2 {
    type Response = Vec<u8>;

    fn process(&self, _challenge: &[u8]) -> Self::Response {
        format!(
            "user={}\x01auth=Bearer {}\x01\x01",
            self.user, self.token
        )
        .into_bytes()
    }
}

type ImapSession = Session<TlsStream<TcpStream>>;

fn connect(email: &str, token: &str) -> Result<ImapSession, String> {
    let tls = TlsConnector::builder()
        .build()
        .map_err(|err| format!("初始化 TLS 失败：{err}"))?;
    let client = imap::connect((IMAP_HOST, IMAP_PORT), IMAP_HOST, &tls)
        .map_err(|err| format!("连接 IMAP 失败：{err}"))?;
    let auth = XOAuth2 {
        user: email.to_string(),
        token: token.to_string(),
    };
    client
        .authenticate("XOAUTH2", &auth)
        .map_err(|(err, _)| format!("IMAP 认证失败：{err}"))
}

fn with_session<T>(
    email: &str,
    token: &str,
    action: impl Fn(&mut ImapSession) -> Result<T, String>,
) -> Result<T, String> {
    let mut last_error = String::new();
    for attempt in 0..2 {
        match connect(email, token).and_then(|mut session| {
            let result = action(&mut session);
            let _ = session.logout();
            result
        }) {
            Ok(value) => return Ok(value),
            Err(err) => {
                last_error = err;
                if attempt == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(800));
                }
            }
        }
    }
    Err(last_error)
}

fn since_date(days: i64) -> String {
    (Local::now() - ChronoDuration::days(days))
        .format("%d-%b-%Y")
        .to_string()
}

fn select_sent(session: &mut ImapSession) -> Result<&'static str, String> {
    for folder in ["Sent", "\"Sent Items\""] {
        if session.examine(folder).is_ok() {
            return Ok(folder);
        }
    }
    Err("找不到 Sent / Sent Items 文件夹".to_string())
}

/// 在 Sent 文件夹确认「收件人 + 主题」都匹配的邮件。
///
/// 实测微软会在 Sent 副本里**重写 Message-ID**（变成 `DS0PP...@prod.outlook.com`），
/// 所以不能用发信时的 Message-ID 搜索；改为按 TO + 发送日搜索，再比对解码后的 Subject。
pub fn check_sent(
    email: &str,
    token: &str,
    to_addr: &str,
    subject: &str,
    sent_at: f64,
) -> Result<bool, String> {
    if to_addr.contains('"') || subject.contains('"') {
        return Err("地址或主题含引号，拒绝搜索".to_string());
    }
    let (since, before) = date_window(sent_at);
    with_session(email, token, |session| {
        let folder = select_sent(session)?;
        let query = format!("TO \"{to_addr}\" SINCE {since} BEFORE {before}");
        let ids = session
            .search(&query)
            .map_err(|err| format!("搜索 Sent 失败：{err}"))?;
        let mut seqs: Vec<u32> = ids.into_iter().collect();
        seqs.sort_unstable();
        tracing::debug!("IMAP {folder}: TO 搜索命中 {} 封", seqs.len());
        for seq in seqs.iter().rev().take(50) {
            let fetches = session
                .fetch(
                    seq.to_string(),
                    "(BODY.PEEK[HEADER.FIELDS (MESSAGE-ID SUBJECT TO DATE)])",
                )
                .map_err(|err| format!("读取 Sent 头失败：{err}"))?;
            for fetch in fetches.iter() {
                let Some(header) = fetch.header() else {
                    continue;
                };
                let text = String::from_utf8_lossy(header);
                let raw_subject = header_value(&text, "subject").unwrap_or_default();
                let decoded = decode_header(&raw_subject);
                let to_value = header_value(&text, "to").unwrap_or_default();
                tracing::debug!(
                    "Sent #{} to={} subject={}",
                    seq,
                    to_value.trim(),
                    decoded
                );
                if to_value.to_lowercase().contains(&to_addr.to_lowercase())
                    && decoded.trim() == subject.trim()
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    })
}

fn date_window(sent_at: f64) -> (String, String) {
    let stamp = sent_at.max(0.0) as i64;
    let day = Local
        .timestamp_opt(stamp, 0)
        .single()
        .unwrap_or_else(Local::now);
    (
        (day - ChronoDuration::days(1))
            .format("%d-%b-%Y")
            .to_string(),
        (day + ChronoDuration::days(2))
            .format("%d-%b-%Y")
            .to_string(),
    )
}

/// 取一个头部字段，支持折行（以空格/Tab 开头的续行）。
pub fn header_value(raw: &str, name: &str) -> Option<String> {
    let mut value: Option<String> = None;
    for line in raw.lines() {
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some(existing) = value.as_mut() {
                existing.push(' ');
                existing.push_str(line.trim());
            }
            continue;
        }
        if let Some((key, rest)) = line.split_once(':') {
            if value.is_some() {
                break;
            }
            if key.eq_ignore_ascii_case(name) {
                value = Some(rest.trim().to_string());
            }
        }
    }
    value
}

/// 解码 RFC 2047 的 UTF-8 encoded-word（B/Q）。其他字符集原样保留。
pub fn decode_header(value: &str) -> String {
    let mut out = String::new();
    let mut rest = value;
    let mut last_encoded = false;
    while let Some(start) = rest.find("=?") {
        let between = &rest[..start];
        if !(last_encoded && between.trim().is_empty()) {
            out.push_str(between);
        }
        let after = &rest[start + 2..];
        let Some(end) = after.find("?=") else {
            out.push_str(&rest[start..]);
            return out.trim().to_string();
        };
        let token = &after[..end];
        let mut parts = token.splitn(3, '?');
        let charset = parts.next().unwrap_or("").to_ascii_lowercase();
        let encoding = parts.next().unwrap_or("").to_ascii_uppercase();
        let data = parts.next().unwrap_or("");
        let decoded = if charset.starts_with("utf-8") || charset == "utf8" {
            match encoding.as_str() {
                "B" => STANDARD
                    .decode(data)
                    .ok()
                    .map(|bytes| String::from_utf8_lossy(&bytes).to_string()),
                "Q" => Some(q_decode(data)),
                _ => None,
            }
        } else {
            None
        };
        match decoded {
            Some(text) => {
                out.push_str(&text);
                last_encoded = true;
            }
            None => {
                out.push_str(&rest[start..start + 2 + end + 2]);
                last_encoded = false;
            }
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out.replace(['\r', '\n'], " ").trim().to_string()
}

fn q_decode(data: &str) -> String {
    let bytes = data.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'_' => {
                out.push(b' ');
                index += 1;
            }
            b'=' if index + 2 < bytes.len() => {
                let hex = &data[index + 1..index + 3];
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    index += 3;
                } else {
                    out.push(bytes[index]);
                    index += 1;
                }
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

#[derive(Debug, Clone)]
pub struct BounceHit {
    pub recipient: String,
}

/// 扫 INBOX 里最近 7 天的退信通知，返回正文中出现的收件人地址。
/// 不用 SUBJECT 搜索中文（规范 §4.1），而是取回最近 150 封的 Subject 解码后本地判断，
/// 同时支持英文和中文退信主题。
pub fn scan_bounces(email: &str, token: &str) -> Result<Vec<BounceHit>, String> {
    with_session(email, token, |session| {
        session
            .examine("INBOX")
            .map_err(|err| format!("打开 INBOX 失败：{err}"))?;
        let ids = session
            .search(&format!("SINCE {}", since_date(7)))
            .map_err(|err| format!("搜索 INBOX 失败：{err}"))?;
        let mut seqs: Vec<u32> = ids.into_iter().collect();
        if seqs.is_empty() {
            return Ok(Vec::new());
        }
        seqs.sort_unstable();
        let start = seqs[seqs.len().saturating_sub(150)];
        let end = *seqs.last().unwrap_or(&start);

        let headers = session
            .fetch(
                format!("{start}:{end}"),
                "(BODY.PEEK[HEADER.FIELDS (SUBJECT)])",
            )
            .map_err(|err| format!("读取 INBOX 头失败：{err}"))?;

        let mut bounce_seqs: Vec<u32> = Vec::new();
        for fetch in headers.iter() {
            let Some(header) = fetch.header() else {
                continue;
            };
            let text = String::from_utf8_lossy(header);
            let raw = header_value(&text, "subject").unwrap_or_default();
            let subject = decode_header(&raw);
            if looks_like_bounce(&subject) {
                bounce_seqs.push(fetch.message);
            }
        }

        let mut recipients: HashSet<String> = HashSet::new();
        for seq in bounce_seqs.iter().take(50) {
            let fetches = match session.fetch(seq.to_string(), "(BODY.PEEK[TEXT])") {
                Ok(fetches) => fetches,
                Err(_) => continue,
            };
            for fetch in fetches.iter() {
                let Some(body) = fetch.text() else {
                    continue;
                };
                let text = String::from_utf8_lossy(body);
                for addr in extract_emails(&text) {
                    if !addr.eq_ignore_ascii_case(email) {
                        recipients.insert(addr);
                    }
                }
            }
        }

        let mut hits: Vec<BounceHit> = recipients
            .into_iter()
            .map(|recipient| BounceHit { recipient })
            .collect();
        hits.sort_by(|a, b| a.recipient.cmp(&b.recipient));
        Ok(hits)
    })
}

/// 判断主题是否像退信通知（英文 + 中文）。
pub fn looks_like_bounce(subject: &str) -> bool {
    let lower = subject.to_lowercase();
    const MARKERS: [&str; 15] = [
        "undeliverable",
        "delivery status notification",
        "mail delivery failed",
        "undelivered mail returned",
        "returned to sender",
        "failure notice",
        "delivery failure",
        "退信",
        "投递失败",
        "未送达",
        "传递状态",
        "无法送达",
        "发送失败",
        "邮件退回",
        "退件",
    ];
    MARKERS.iter().any(|marker| lower.contains(marker))
}

/// 从 DSN 正文里提取邮箱候选。纯函数，方便单测。
pub fn extract_emails(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut token = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '%' | '+' | '-' | '@') {
            token.push(ch);
        } else {
            push_email(&mut token, &mut found);
        }
    }
    push_email(&mut token, &mut found);
    found.sort();
    found.dedup();
    found
}

fn push_email(token: &mut String, found: &mut Vec<String>) {
    let candidate = token.trim_matches('.').to_lowercase();
    token.clear();
    if is_valid_email(&candidate) {
        found.push(candidate);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_dsn_recipients() {
        let text = "Final-Recipient: rfc822; Bad.User@Example.com\n\
                    Original-Recipient: rfc822; bad.user@example.com\n\
                    <another@example.org> said: 550\n\
                    not-an-email @ bad";
        let emails = extract_emails(text);
        assert!(emails.contains(&"bad.user@example.com".to_string()));
        assert!(emails.contains(&"another@example.org".to_string()));
        assert!(!emails.iter().any(|item| item == "not-an-email"));
    }

    #[test]
    fn since_date_is_imap_shape() {
        let value = since_date(7);
        assert_eq!(value.len(), 11);
        assert_eq!(value.chars().nth(2), Some('-'));
    }

    #[test]
    fn detects_bounce_subjects_in_both_languages() {
        assert!(looks_like_bounce("Undeliverable: Mail delivery failed"));
        assert!(looks_like_bounce("退信通知：投递失败"));
        assert!(looks_like_bounce("邮件未送达"));
        assert!(!looks_like_bounce("十二月产品更新"));
    }

    #[test]
    fn decodes_rfc2047_subjects() {
        assert_eq!(
            decode_header("=?utf-8?b?5Y2B5LqM5pyI5Lqn5ZOB5pu05paw?="),
            "十二月产品更新"
        );
        assert_eq!(
            decode_header("=?utf-8?q?Hello_=E4=B8=96=E7=95=8C?="),
            "Hello 世界"
        );
        assert_eq!(
            decode_header("=?utf-8?b?6YKu5Lu26YCa6YGT5qOA5p+l?= 2026-12-05"),
            "邮件通道检查 2026-12-05"
        );
    }

    #[test]
    fn reads_folded_header_values() {
        let raw = "To: <a@b.com>\r\nSubject: =?utf-8?b?5L2g5aW9?=\r\n =?utf-8?b?5LiW55WM?=\r\n";
        let subject = header_value(raw, "subject").unwrap();
        assert_eq!(decode_header(&subject), "你好世界");
    }
}

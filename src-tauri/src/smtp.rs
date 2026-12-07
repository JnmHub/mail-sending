//! SMTP 投递：`smtp-mail.outlook.com:587` + STARTTLS + XOAUTH2。
//!
//! 规范 §3：EHLO 两次由 lettre 内部处理；认证机制必须显式声明 XOAUTH2，
//! 因为 lettre 默认只启用 PLAIN/LOGIN。邮件内容规则见规范 §6 / §16.1：
//! 显示名必填、显式 Date/Message-ID、单收件人、HTML 必须带 text 降级。

use lettre::{
    message::{
        header::{ContentDisposition, ContentId, ContentType},
        Mailbox, MultiPart, SinglePart,
    },
    transport::smtp::{
        authentication::{Credentials, Mechanism},
        Error as SmtpError,
    },
    Message, Transport,
};
use std::time::Duration;

pub const SMTP_HOST: &str = "smtp-mail.outlook.com";
pub const OUTBOUND_SPAM_MARKER: &str = "OutboundSpamException";
const SMTP_TIMEOUT: Duration = Duration::from_secs(45);

#[derive(Debug, Clone)]
pub struct Outgoing {
    pub from_email: String,
    pub from_name: String,
    pub to: String,
    pub subject: String,
    /// 纯文本正文；HTML 模式下作为降级正文。
    pub text: String,
    pub html: Option<String>,
}

#[derive(Debug, Clone)]
pub struct OutgoingAttachment {
    pub filename: String,
    pub mime: String,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct OutgoingInlineImage {
    pub cid: String,
    pub filename: String,
    pub mime: String,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub enum SendFailure {
    /// 554 + OutboundSpamException：账号级限流，24h 冷却，不能重试。
    Throttled(String),
    /// 535：token 无效，调用方应重换票一次。
    Auth(String),
    /// 550 / 5xx 内容或收件人问题。
    Rejected(String),
    /// 4xx / 网络 / TLS 等，可稍后重试。
    Retryable(String),
    /// 本地校验失败，没有发出任何网络请求。
    Invalid(String),
}

#[derive(Debug)]
pub enum SendOutcome {
    Sent {
        message_id: String,
        warnings: Vec<String>,
    },
    Failed(SendFailure),
}

impl SendFailure {
    pub fn code(&self) -> &'static str {
        match self {
            SendFailure::Throttled(_) => "throttled",
            SendFailure::Auth(_) => "auth_failed",
            SendFailure::Rejected(_) => "rejected",
            SendFailure::Retryable(_) => "network_error",
            SendFailure::Invalid(_) => "invalid_input",
        }
    }

    pub fn detail(&self) -> &str {
        match self {
            SendFailure::Throttled(d)
            | SendFailure::Auth(d)
            | SendFailure::Rejected(d)
            | SendFailure::Retryable(d)
            | SendFailure::Invalid(d) => d,
        }
    }
}

/// 规范 §6.1：主题/正文不要出现「测试」「test」「验证码」。
pub fn content_warnings(subject: &str, body: &str) -> Vec<String> {
    let mut warnings = Vec::new();
    let subject_lower = subject.to_lowercase();
    if subject_lower.contains("test") || subject.contains("测试") {
        warnings.push("主题包含「测试 / test」，实测容易进垃圾箱".to_string());
    }
    if subject.contains("验证码") {
        warnings.push("主题包含「验证码」，容易被判为钓鱼".to_string());
    }
    let body_lower = body.to_lowercase();
    if body_lower.contains("test") || body.contains("测试") {
        warnings.push("正文包含「测试 / test」".to_string());
    }
    warnings
}

/// 构造 RFC 5322 邮件。`Message-ID` 固定用 `@hotmail.com` 域名（规范 §6.1）。
fn build_message(
    outgoing: &Outgoing,
    attachments: &[OutgoingAttachment],
    inline_images: &[OutgoingInlineImage],
) -> Result<(Message, String), String> {
    let from_name = outgoing.from_name.trim();
    if from_name.is_empty() {
        return Err("缺少发件人显示名：裸地址实测容易进垃圾箱".to_string());
    }
    if outgoing.from_email.contains('+') {
        return Err("From 必须是主地址，加号别名不能发信".to_string());
    }
    if outgoing.to.contains(',') || outgoing.to.contains(';') {
        return Err("一次只能有一个收件人".to_string());
    }

    let from_addr = outgoing
        .from_email
        .parse()
        .map_err(|err| format!("发件地址无效：{err}"))?;
    let to = outgoing
        .to
        .parse::<Mailbox>()
        .map_err(|err| format!("收件地址无效：{err}"))?;

    let message_id = format!("<{}@hotmail.com>", uuid::Uuid::new_v4());
    let builder = Message::builder()
        .from(Mailbox::new(Some(from_name.to_string()), from_addr))
        .to(to)
        .subject(outgoing.subject.clone())
        .date_now()
        .message_id(Some(message_id.clone()));

    let html_body = outgoing
        .html
        .as_deref()
        .filter(|html| !html.trim().is_empty());
    let message = if !inline_images.is_empty() {
        let mut related = MultiPart::related().build();
        related = match html_body {
            Some(html) => related.multipart(MultiPart::alternative_plain_html(
                outgoing.text.clone(),
                html.to_string(),
            )),
            None => related.singlepart(
                SinglePart::builder()
                    .header(ContentType::TEXT_PLAIN)
                    .body(outgoing.text.clone()),
            ),
        };
        for image in inline_images {
            let content_type = ContentType::parse(&image.mime)
                .unwrap_or_else(|_| ContentType::parse("application/octet-stream").unwrap());
            related = related.singlepart(
                SinglePart::builder()
                    .header(content_type)
                    .header(ContentId::from(format!("<{}>", image.cid)))
                    .header(ContentDisposition::inline_with_name(&image.filename))
                    .body(image.data.clone()),
            );
        }
        if attachments.is_empty() {
            builder
                .multipart(related)
                .map_err(|err| format!("构造内嵌图片邮件失败：{err}"))?
        } else {
            let mut mixed = MultiPart::mixed().build().multipart(related);
            for attachment in attachments {
                let content_type = ContentType::parse(&attachment.mime)
                    .unwrap_or_else(|_| ContentType::parse("application/octet-stream").unwrap());
                mixed = mixed.singlepart(
                    SinglePart::builder()
                        .header(content_type)
                        .header(ContentDisposition::attachment(&attachment.filename))
                        .body(attachment.data.clone()),
                );
            }
            builder
                .multipart(mixed)
                .map_err(|err| format!("构造附件邮件失败：{err}"))?
        }
    } else if attachments.is_empty() {
        match html_body {
            Some(html) => builder
                .multipart(MultiPart::alternative_plain_html(
                    outgoing.text.clone(),
                    html.to_string(),
                ))
                .map_err(|err| format!("构造 HTML 邮件失败：{err}"))?,
            None => builder
                .singlepart(
                    SinglePart::builder()
                        .header(ContentType::TEXT_PLAIN)
                        .body(outgoing.text.clone()),
                )
                .map_err(|err| format!("构造纯文本邮件失败：{err}"))?,
        }
    } else {
        let mut mixed = MultiPart::mixed().build();
        mixed = match html_body {
            Some(html) => mixed.multipart(MultiPart::alternative_plain_html(
                outgoing.text.clone(),
                html.to_string(),
            )),
            None => mixed.singlepart(
                SinglePart::builder()
                    .header(ContentType::TEXT_PLAIN)
                    .body(outgoing.text.clone()),
            ),
        };
        for attachment in attachments {
            let content_type = ContentType::parse(&attachment.mime)
                .unwrap_or_else(|_| ContentType::parse("application/octet-stream").unwrap());
            mixed = mixed.singlepart(
                SinglePart::builder()
                    .header(content_type)
                    .header(ContentDisposition::attachment(&attachment.filename))
                    .body(attachment.data.clone()),
            );
        }
        builder
            .multipart(mixed)
            .map_err(|err| format!("构造附件邮件失败：{err}"))?
    };

    Ok((message, message_id))
}

pub fn send(
    outgoing: &Outgoing,
    attachments: &[OutgoingAttachment],
    inline_images: &[OutgoingInlineImage],
    access_token: &str,
) -> SendOutcome {
    let (message, message_id) = match build_message(outgoing, attachments, inline_images) {
        Ok(value) => value,
        Err(detail) => return SendOutcome::Failed(SendFailure::Invalid(detail)),
    };

    let credentials = Credentials::new(outgoing.from_email.clone(), access_token.to_string());
    let transport = match SmtpTransportBuilder::build(credentials) {
        Ok(transport) => transport,
        Err(detail) => return SendOutcome::Failed(SendFailure::Retryable(detail)),
    };

    match transport.send(&message) {
        Ok(_) => SendOutcome::Sent {
            message_id,
            warnings: content_warnings(&outgoing.subject, &outgoing.text),
        },
        Err(err) => SendOutcome::Failed(classify(&err)),
    }
}

struct SmtpTransportBuilder;

impl SmtpTransportBuilder {
    fn build(
        credentials: Credentials,
    ) -> Result<lettre::SmtpTransport, String> {
        let builder = lettre::SmtpTransport::starttls_relay(SMTP_HOST)
            .map_err(|err| format!("初始化 STARTTLS 失败：{err}"))?;
        Ok(builder
            .credentials(credentials)
            .authentication(vec![Mechanism::Xoauth2])
            .timeout(Some(SMTP_TIMEOUT))
            .build())
    }
}

pub fn classify(err: &SmtpError) -> SendFailure {
    let detail = err.to_string();
    classify_parts(err.status().map(u16::from), &detail)
}

pub fn classify_parts(code: Option<u16>, detail: &str) -> SendFailure {
    if detail.contains(OUTBOUND_SPAM_MARKER) {
        return SendFailure::Throttled(detail.to_string());
    }
    match code {
        Some(535) => SendFailure::Auth(detail.to_string()),
        Some(534) => SendFailure::Auth(detail.to_string()),
        Some(550) | Some(551) | Some(552) | Some(553) | Some(554) => {
            SendFailure::Rejected(detail.to_string())
        }
        Some(code) if (500..600).contains(&code) => SendFailure::Rejected(detail.to_string()),
        _ => SendFailure::Retryable(detail.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outgoing() -> Outgoing {
        Outgoing {
            from_email: "sender@hotmail.com".into(),
            from_name: "TokenAV 团队".into(),
            to: "to@example.com".into(),
            subject: "周四的产品更新".into(),
            text: "你好，这是一封纯文本邮件。".into(),
            html: None,
        }
    }

    #[test]
    fn plain_message_has_required_headers() {
        let (message, message_id) = build_message(&outgoing(), &[], &[]).unwrap();
        let raw = String::from_utf8(message.formatted()).unwrap();
        assert!(raw.contains("From: "));
        assert!(raw.contains("To: to@example.com"));
        assert!(raw.contains(&format!("Message-ID: {message_id}")));
        assert!(raw.contains("Date: "));
        assert!(!raw.to_lowercase().contains("\ncc:"));
        assert!(!raw.to_lowercase().contains("\nbcc:"));
        assert!(raw.contains("text/plain"));
        assert!(message_id.ends_with("@hotmail.com>"));
        // 中文标题和显示名必须按 RFC 2047 编码，不能直接塞 8bit。
        assert!(raw.to_lowercase().contains("=?utf-8?"));
    }

    #[test]
    fn html_message_includes_text_fallback() {
        let mut msg = outgoing();
        msg.html = Some("<p>你好，<b>世界</b></p>".into());
        let (message, _) = build_message(&msg, &[], &[]).unwrap();
        let raw = String::from_utf8(message.formatted()).unwrap();
        assert!(raw.contains("multipart/alternative"));
        assert!(raw.contains("text/plain"));
        assert!(raw.contains("text/html"));
        // 两种格式都必须声明 utf-8
        assert_eq!(raw.matches("charset=utf-8").count(), 2);
    }

    #[test]
    fn attachment_message_uses_mixed_multipart() {
        let mut msg = outgoing();
        msg.html = Some("<p>见附件</p>".into());
        let attachments = vec![OutgoingAttachment {
            filename: "poster.png".into(),
            mime: "image/png".into(),
            data: vec![0x89, 0x50, 0x4e, 0x47],
        }];
        let (message, _) = build_message(&msg, &attachments, &[]).unwrap();
        let raw = String::from_utf8(message.formatted()).unwrap();
        assert!(raw.contains("multipart/mixed"));
        assert!(raw.contains("multipart/alternative"));
        assert!(raw.contains("Content-Disposition: attachment"));
        assert!(raw.contains("poster.png"));
        assert!(raw.contains("Content-Type: image/png"));
    }

    #[test]
    fn inline_image_uses_related_multipart_and_cid() {
        let mut msg = outgoing();
        msg.html = Some("<p><img src=\"cid:logo-123\"></p>".into());
        let images = vec![OutgoingInlineImage {
            cid: "logo-123".into(),
            filename: "logo.png".into(),
            mime: "image/png".into(),
            data: vec![0x89, 0x50, 0x4e, 0x47],
        }];
        let (message, _) = build_message(&msg, &[], &images).unwrap();
        let raw = String::from_utf8(message.formatted()).unwrap();
        assert!(raw.contains("multipart/related"));
        assert!(raw.contains("multipart/alternative"));
        assert!(raw.contains("Content-ID: <logo-123>"));
        assert!(raw.contains("Content-Disposition: inline"));
        assert!(raw.contains("Content-Type: image/png"));
    }

    #[test]
    fn rejects_missing_display_name_and_aliases() {
        let mut msg = outgoing();
        msg.from_name = "   ".into();
        assert!(build_message(&msg, &[], &[]).is_err());

        let mut msg = outgoing();
        msg.from_email = "sender+1@hotmail.com".into();
        assert!(build_message(&msg, &[], &[]).is_err());

        let mut msg = outgoing();
        msg.to = "a@example.com,b@example.com".into();
        assert!(build_message(&msg, &[], &[]).is_err());
    }

    #[test]
    fn classifies_outbound_spam_as_throttled() {
        let detail = "permanent error (554): 5.2.0 STOREDRV.Submission.Exception:OutboundSpamException; Failed to process message";
        match classify_parts(Some(554), detail) {
            SendFailure::Throttled(_) => {}
            other => panic!("应判为限流，实际 {other:?}"),
        }
    }

    #[test]
    fn classifies_auth_and_rejections() {
        assert!(matches!(
            classify_parts(Some(535), "535 5.7.3 Authentication unsuccessful"),
            SendFailure::Auth(_)
        ));
        assert!(matches!(
            classify_parts(Some(550), "550 5.7.1 rejected"),
            SendFailure::Rejected(_)
        ));
        assert!(matches!(
            classify_parts(Some(421), "421 try later"),
            SendFailure::Retryable(_)
        ));
        assert!(matches!(
            classify_parts(None, "tls error"),
            SendFailure::Retryable(_)
        ));
    }

    #[test]
    fn warns_on_test_subject() {
        let warnings = content_warnings("测试邮件", "正文");
        assert_eq!(warnings.len(), 1);
        assert!(content_warnings("产品更新", "正常正文").is_empty());
    }
}

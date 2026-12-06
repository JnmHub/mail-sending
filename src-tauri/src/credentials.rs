//! 凭据文件解析：`email----password----clientId----refreshToken`

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credential {
    pub email: String,
    pub password: String,
    pub client_id: String,
    pub refresh_token: String,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("字段数不是 4（实际 {0}）")]
    FieldCount(usize),
    #[error("邮箱格式不正确")]
    InvalidEmail,
    #[error("{0} 为空")]
    EmptyField(&'static str),
}

/// 解析一行。空行返回 `Ok(None)`。
pub fn parse_line(line: &str) -> Result<Option<Credential>, ParseError> {
    let trimmed = line.trim().trim_start_matches('\u{feff}');
    if trimmed.is_empty() {
        return Ok(None);
    }

    let fields: Vec<&str> = trimmed.split("----").map(str::trim).collect();
    if fields.len() != 4 {
        return Err(ParseError::FieldCount(fields.len()));
    }

    let email = fields[0];
    if !email.contains('@') || email.starts_with('@') || email.ends_with('@') {
        return Err(ParseError::InvalidEmail);
    }
    if fields[1].is_empty() {
        return Err(ParseError::EmptyField("password"));
    }
    if fields[2].is_empty() {
        return Err(ParseError::EmptyField("clientId"));
    }
    if fields[3].is_empty() {
        return Err(ParseError::EmptyField("refreshToken"));
    }

    Ok(Some(Credential {
        email: email.to_lowercase(),
        password: fields[1].to_string(),
        client_id: fields[2].to_string(),
        refresh_token: fields[3].to_string(),
    }))
}

#[derive(Debug, Default)]
pub struct ParseReport {
    pub credentials: Vec<Credential>,
    pub issues: Vec<LineIssue>,
}

#[derive(Debug)]
pub struct LineIssue {
    pub line: usize,
    pub reason: String,
}

pub fn parse_text(text: &str) -> ParseReport {
    let mut report = ParseReport::default();
    for (idx, raw) in text.lines().enumerate() {
        match parse_line(raw) {
            Ok(Some(cred)) => report.credentials.push(cred),
            Ok(None) => {}
            Err(err) => report.issues.push(LineIssue {
                line: idx + 1,
                reason: err.to_string(),
            }),
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = "sender001@hotmail.com----pw----9e5f94bc-e8a4-4e73-b8be-63364c29d753----0.AXoAabc";

    #[test]
    fn parses_valid_line() {
        let cred = parse_line(VALID).unwrap().unwrap();
        assert_eq!(cred.email, "sender001@hotmail.com");
        assert_eq!(cred.password, "pw");
        assert_eq!(cred.client_id, "9e5f94bc-e8a4-4e73-b8be-63364c29d753");
        assert_eq!(cred.refresh_token, "0.AXoAabc");
    }

    #[test]
    fn skips_blank_and_strips_bom() {
        assert!(parse_line("   ").unwrap().is_none());
        let with_bom = format!("\u{feff}{VALID}");
        assert!(parse_line(&with_bom).unwrap().is_some());
    }

    #[test]
    fn rejects_wrong_field_count() {
        assert_eq!(
            parse_line("a@b.com----pw----cid").unwrap_err(),
            ParseError::FieldCount(3)
        );
    }

    #[test]
    fn rejects_empty_token() {
        let line = "a@b.com----pw----cid----";
        assert!(matches!(
            parse_line(line).unwrap_err(),
            ParseError::EmptyField("refreshToken")
        ));
    }

    #[test]
    fn report_keeps_good_lines_and_reports_bad_ones() {
        let text = format!("{VALID}\r\nnot-a-line\r\n\r\n{VALID}");
        let report = parse_text(&text);
        assert_eq!(report.credentials.len(), 2);
        assert_eq!(report.issues.len(), 1);
        assert_eq!(report.issues[0].line, 2);
    }
}

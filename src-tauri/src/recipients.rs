//! 收件人文本导入（规范 §18.2 / §17.2）。
//!
//! 支持一行一个地址，也支持 `email,name` / `email,name,tags`（逗号或 Tab 分隔）。
//! 文件内去重；数据库层 `email UNIQUE` 再去重一次。

use serde::Serialize;

#[derive(Debug, Clone)]
pub struct RecipientInput {
    pub email: String,
    pub name: String,
    pub tags: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportIssue {
    pub line: usize,
    pub reason: String,
}

pub fn parse_text(text: &str) -> (Vec<RecipientInput>, Vec<ImportIssue>) {
    let mut rows: Vec<RecipientInput> = Vec::new();
    let mut issues = Vec::new();

    for (index, raw) in text.lines().enumerate() {
        let line_no = index + 1;
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let fields: Vec<&str> = if line.contains('\t') {
            line.split('\t').map(str::trim).collect()
        } else {
            line.split(',').map(str::trim).collect()
        };
        let email = fields.first().copied().unwrap_or("");
        if !is_valid_email(email) {
            issues.push(ImportIssue {
                line: line_no,
                reason: format!("无效邮箱：{email}"),
            });
            continue;
        }
        if rows.iter().any(|row| row.email.eq_ignore_ascii_case(email)) {
            issues.push(ImportIssue {
                line: line_no,
                reason: "文件内重复".to_string(),
            });
            continue;
        }

        rows.push(RecipientInput {
            email: email.to_lowercase(),
            name: fields.get(1).copied().unwrap_or("").to_string(),
            tags: fields.get(2).copied().unwrap_or("").to_string(),
        });
    }

    (rows, issues)
}

pub fn is_valid_email(value: &str) -> bool {
    if value.len() > 254 || value.chars().any(char::is_whitespace) {
        return false;
    }
    let mut parts = value.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && !value.contains(',')
        && !value.contains(';')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_name_and_tags() {
        let text = "a@b.com\nc@d.com,张三\ne@f.com,李四,vip,old\n# comment\nbad-line\n";
        let (rows, issues) = parse_text(text);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1].name, "张三");
        assert_eq!(rows[2].tags, "vip");
        assert_eq!(issues.len(), 1);
    }

    #[test]
    fn dedupes_within_file_case_insensitively() {
        let (rows, issues) = parse_text("A@b.com\na@B.com\n");
        assert_eq!(rows.len(), 1);
        assert_eq!(issues.len(), 1);
    }

    #[test]
    fn validates_email_shape() {
        assert!(is_valid_email("a@b.com"));
        assert!(!is_valid_email("a@b"));
        assert!(!is_valid_email("a b@c.com"));
        assert!(!is_valid_email("a@b.com,c@d.com"));
    }
}

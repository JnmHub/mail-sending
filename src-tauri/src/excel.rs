//! Excel 收件人导入（.xlsx / .xls / .xlsm）。
//!
//! 在任意 sheet 的前 30 行里找「邮箱 / email / 邮件地址」表头，
//! 可选「姓名 / name / 用户名 / 昵称」列；找不到表头时退化为：
//! 选前 50 行里有效邮箱最多的列。

use crate::recipients::{is_valid_email, ImportIssue, RecipientInput};
use calamine::{open_workbook_auto, Data, Range, Reader};
use std::collections::HashSet;

pub fn parse_xlsx(path: &str) -> Result<(Vec<RecipientInput>, Vec<ImportIssue>), String> {
    let mut workbook =
        open_workbook_auto(path).map_err(|err| format!("打开 Excel 失败：{err}"))?;
    let sheet_names = workbook.sheet_names();
    let mut issues = Vec::new();

    for sheet in &sheet_names {
        let range = match workbook.worksheet_range(sheet) {
            Ok(range) => range,
            Err(_) => continue,
        };
        if let Some((header_row, email_col, name_col)) = find_header(&range) {
            let (rows, mut sheet_issues) =
                extract_rows(&range, header_row + 1, email_col, name_col, sheet);
            issues.append(&mut sheet_issues);
            if !rows.is_empty() {
                return Ok((rows, issues));
            }
        }
    }

    // 没找到表头：选邮箱最多的列
    for sheet in &sheet_names {
        let range = match workbook.worksheet_range(sheet) {
            Ok(range) => range,
            Err(_) => continue,
        };
        if let Some(email_col) = guess_email_column(&range) {
            let (rows, mut sheet_issues) = extract_rows(&range, 0, email_col, None, sheet);
            issues.append(&mut sheet_issues);
            if !rows.is_empty() {
                return Ok((rows, issues));
            }
        }
    }

    Err("Excel 里没有找到邮箱列（表头需包含「邮箱」或「email」）".to_string())
}

fn find_header(range: &Range<Data>) -> Option<(usize, usize, Option<usize>)> {
    for (row_index, row) in range.rows().enumerate().take(30) {
        let mut email_col = None;
        let mut name_col = None;
        for (col_index, cell) in row.iter().enumerate() {
            let text = cell.to_string().trim().to_lowercase();
            if is_email_header(&text) {
                email_col = Some(col_index);
            } else if is_name_header(&text) {
                name_col = Some(col_index);
            }
        }
        if let Some(email_col) = email_col {
            return Some((row_index, email_col, name_col));
        }
    }
    None
}

fn is_email_header(text: &str) -> bool {
    matches!(
        text.trim().to_lowercase().as_str(),
        "邮箱" | "邮箱地址" | "邮件地址" | "用户邮箱" | "email" | "e-mail" | "email address"
    )
}

fn is_name_header(text: &str) -> bool {
    matches!(
        text.trim().to_lowercase().as_str(),
        "姓名" | "名字" | "名称" | "用户名" | "用户名称" | "昵称" | "name" | "username"
    )
}

fn guess_email_column(range: &Range<Data>) -> Option<usize> {
    let mut best: Option<(usize, usize)> = None;
    for row in range.rows().take(50) {
        for (col_index, cell) in row.iter().enumerate() {
            let value = cell.to_string();
            if is_valid_email(value.trim()) {
                let entry = best.get_or_insert((col_index, 0));
                if entry.0 == col_index {
                    entry.1 += 1;
                }
            }
        }
    }
    best.map(|(col, _)| col)
}

fn extract_rows(
    range: &Range<Data>,
    start_row: usize,
    email_col: usize,
    name_col: Option<usize>,
    sheet: &str,
) -> (Vec<RecipientInput>, Vec<ImportIssue>) {
    let mut rows = Vec::new();
    let mut issues = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for (offset, row) in range.rows().enumerate().skip(start_row) {
        let email = row
            .get(email_col)
            .map(|cell| cell.to_string().trim().to_string())
            .unwrap_or_default();
        if email.is_empty() {
            continue;
        }
        if !is_valid_email(&email) {
            issues.push(ImportIssue {
                line: offset + 1,
                reason: format!("[{sheet}] 无效邮箱：{email}"),
            });
            continue;
        }
        let lower = email.to_lowercase();
        if !seen.insert(lower.clone()) {
            issues.push(ImportIssue {
                line: offset + 1,
                reason: format!("[{sheet}] 文件内重复：{email}"),
            });
            continue;
        }
        let name = name_col
            .and_then(|index| row.get(index))
            .map(|cell| cell.to_string().trim().to_string())
            .unwrap_or_default();
        rows.push(RecipientInput {
            email: lower,
            name,
            tags: String::new(),
        });
    }

    (rows, issues)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_headers() {
        assert!(is_email_header("邮箱"));
        assert!(is_email_header("E-Mail"));
        assert!(is_name_header("姓名"));
        assert!(!is_email_header("用户 ID"));
    }
}

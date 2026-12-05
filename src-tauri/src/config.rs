use std::env;
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_PORT: u16 = 17321;

pub fn port() -> u16 {
    env::var("MAILER_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}

pub fn headless() -> bool {
    matches!(
        env::var("MAILER_NO_WINDOW").as_deref(),
        Ok("1") | Ok("true") | Ok("TRUE")
    )
}

/// 自动 IMAP 核对默认开启；`MAILER_IMAP_AUTO=0` 可关闭。
pub fn imap_auto() -> bool {
    !matches!(
        env::var("MAILER_IMAP_AUTO").as_deref(),
        Ok("0") | Ok("false") | Ok("FALSE")
    )
}

/// 数据目录：默认 `%APPDATA%\mail-sending`，可用 `MAILER_DATA_DIR` 覆盖。
/// 规范里的 `data/mailer.db` 是开发期约定，桌面端放到系统数据目录更稳妥。
pub fn data_dir() -> PathBuf {
    if let Ok(dir) = env::var("MAILER_DATA_DIR") {
        return PathBuf::from(dir);
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("mail-sending")
}

pub fn db_path() -> PathBuf {
    data_dir().join("mailer.db")
}

pub fn ensure_data_dir() -> std::io::Result<()> {
    fs::create_dir_all(data_dir())
}

/// 凭据文件解析顺序：
/// 1. `MAILER_CREDENTIALS`
/// 2. `<data_dir>/outlook-mailboxes.txt`
/// 3. `./run/outlook-mailboxes.txt`
/// 4. 仓库内 `run/outlook-mailboxes.txt`（开发期）
pub fn credentials_path() -> PathBuf {
    if let Ok(p) = env::var("MAILER_CREDENTIALS") {
        return PathBuf::from(p);
    }
    let data = data_dir().join("outlook-mailboxes.txt");
    let candidates = [
        PathBuf::from("run/outlook-mailboxes.txt"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../run/outlook-mailboxes.txt"),
    ];
    candidates
        .into_iter()
        .find(|p| p.exists())
        .unwrap_or(data)
}

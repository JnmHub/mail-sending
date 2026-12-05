pub mod api;
pub mod campaigns;
pub mod config;
pub mod credentials;
pub mod db;
pub mod imap_check;
pub mod oauth;
pub mod recipients;
pub mod scheduler;
pub mod smtp;
pub mod templates;
pub mod tokens;

use tracing_subscriber::EnvFilter;

pub fn start() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    config::ensure_data_dir()?;
    let db = db::Db::new(config::db_path());
    db.init()?;

    let state = api::AppState::new(db);
    let port = config::port();

    // 先同步绑定端口，确保 Tauri 窗口打开时 API 已就绪。
    let listener = std::net::TcpListener::bind(("127.0.0.1", port))?;
    listener.set_nonblocking(true)?;
    let server = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()?;
        runtime.block_on(api::serve(listener, state))
    });

    if config::headless() {
        tracing::info!("headless 模式：仅启动 API");
        return match server.join() {
            Ok(result) => result,
            Err(_) => anyhow::bail!("API 线程异常退出"),
        };
    }

    tauri::Builder::default()
        .run(tauri::generate_context!())
        .map_err(|err| anyhow::anyhow!("Tauri 启动失败: {err}"))?;

    Ok(())
}

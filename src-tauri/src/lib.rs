pub mod api;
pub mod campaigns;
pub mod config;
pub mod coupons;
pub mod credentials;
pub mod db;
pub mod excel;
pub mod imap_check;
pub mod oauth;
pub mod ops;
pub mod recipients;
pub mod scheduler;
pub mod smtp;
pub mod sub2api;
pub mod templates;
pub mod tokens;
pub mod verifier;

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, WindowEvent,
};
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
        .setup(|app| {
            let show = MenuItem::with_id(app, "show", "显示窗口", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;

            let mut tray = TrayIconBuilder::with_id("main-tray")
                .tooltip("微软邮箱群发器")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            // 关闭窗口 = 最小化到托盘；发信 worker 继续跑。彻底退出走托盘菜单。
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .map_err(|err| anyhow::anyhow!("Tauri 启动失败: {err}"))?;

    Ok(())
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(err) = mail_sending_lib::start() {
        eprintln!("启动失败: {err:#}");
        std::process::exit(1);
    }
}

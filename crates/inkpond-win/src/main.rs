#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod support;

#[cfg(any(windows, inkpond_check))]
mod app;
#[cfg(any(windows, inkpond_check))]
mod desktop;
#[cfg(any(windows, inkpond_check))]
mod system;
#[cfg(any(windows, inkpond_check))]
mod taskbar;
#[cfg(any(windows, inkpond_check))]
mod tray;

#[cfg(windows)]
fn main() {
    let windowed = std::env::args().any(|a| a == "--windowed");
    if let Err(e) = app::run(windowed) {
        app::log_line(&format!("fatal: {e}"));
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("inkpond-win runs on Windows only. Use inkpond-preview on other systems.");
    std::process::exit(1);
}

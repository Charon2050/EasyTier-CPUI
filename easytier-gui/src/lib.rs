#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "android")]
pub mod android;
pub mod backend;
pub mod demo;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod elevate;
pub mod i18n;
pub mod model;
pub mod storage;
pub mod theme;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod tray;
pub mod ui;
#[cfg(target_os = "windows")]
pub mod wintun_embed;

pub fn current_exe_path() -> String {
    if let Ok(appimage_path) = std::env::var("APPIMAGE")
        && !appimage_path.is_empty()
    {
        return appimage_path;
    }
    std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn ensure_elevated() -> bool {
    if std::env::var_os("EASYTIER_NO_ELEVATE").is_some()
        || std::env::args().any(|a| a == "--no-elevate")
    {
        return true;
    }
    if elevate::Command::is_elevated() {
        return true;
    }
    let exe_path = current_exe_path();
    let stdcmd = std::process::Command::new(&exe_path);
    match elevate::Command::new(stdcmd).output() {
        Ok(_) => false,
        Err(err) => {
            eprintln!("Elevation failed ({err}), continuing without elevation");
            true
        }
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn run_gui() -> std::process::ExitCode {
    if !ensure_elevated() {
        return std::process::ExitCode::SUCCESS;
    }

    easytier::utils::panic::setup_panic_handler();
    easytier::utils::init_crypto_provider();

    #[cfg(target_os = "windows")]
    if let Err(err) = wintun_embed::ensure_wintun_dll() {
        eprintln!("Warning: could not prepare embedded wintun.dll: {err}");
    }

    #[cfg(target_os = "linux")]
    if let Err(error) = easytier::instance::dns_server::recover_system_dns_at_startup() {
        eprintln!("Could not restore system DNS before startup: {error}");
    }

    let instance = match cpui_desktop::SingleInstance::acquire("cn.easytier.gui") {
        Ok(cpui_desktop::Acquired::Held(inst)) => Some(inst),
        Ok(cpui_desktop::Acquired::Forwarded) => return std::process::ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("SingleInstance check warning: {err}");
            None
        }
    };

    let mut app = ui::EasyTierApp::new_live();
    if let Some(inst) = instance {
        app = app.with_single_instance(inst);
    }

    let options = ui::window_options();
    match cpui::run(options, app) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("EasyTier GUI exited with error: {err}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn run_gui() -> std::process::ExitCode {
    std::process::ExitCode::SUCCESS
}

pub fn run_cli() -> std::process::ExitCode {
    #[cfg(target_os = "windows")]
    if let Err(err) = wintun_embed::ensure_wintun_dll() {
        eprintln!("Warning: could not prepare embedded wintun.dll: {err}");
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async { easytier::core::main().await })
}

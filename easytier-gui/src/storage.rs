use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use parking_lot::RwLock;

use crate::model::{AppSettings, NetworkProfile};

static ANDROID_DATA_DIR: RwLock<Option<PathBuf>> = RwLock::new(None);

#[cfg(target_os = "android")]
pub fn set_android_data_dir(dir: PathBuf) {
    *ANDROID_DATA_DIR.write() = Some(dir);
}

pub fn app_data_dir() -> PathBuf {
    if let Some(dir) = ANDROID_DATA_DIR.read().clone() {
        return dir;
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA")
            && !appdata.trim().is_empty()
        {
            return PathBuf::from(appdata).join("EasyTier-CPUI");
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME")
            && !home.trim().is_empty()
        {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("cn.easytier.gui");
        }
    }

    #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
            && !xdg.trim().is_empty()
        {
            return PathBuf::from(xdg).join("easytier-gui");
        }
        if let Ok(home) = std::env::var("HOME")
            && !home.trim().is_empty()
        {
            return PathBuf::from(home).join(".config").join("easytier-gui");
        }
    }

    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(".easytier-gui")
}

pub fn app_log_dir() -> PathBuf {
    app_data_dir().join("logs")
}

fn profiles_path() -> PathBuf {
    app_data_dir().join("profiles.json")
}

fn settings_path() -> PathBuf {
    app_data_dir().join("settings.json")
}

fn write_atomic(path: &Path, content: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create directory {}", parent.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, content)
        .with_context(|| format!("failed to write temporary file {}", tmp.display()))?;
    fs::rename(&tmp, path)
        .or_else(|_| {
            let _ = fs::remove_file(path);
            fs::rename(&tmp, path)
        })
        .with_context(|| format!("failed to commit {}", path.display()))?;
    Ok(())
}

pub fn load_settings() -> AppSettings {
    let path = settings_path();
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(settings: &AppSettings) -> Result<()> {
    let json = serde_json::to_vec_pretty(settings)?;
    write_atomic(&settings_path(), &json)
}

pub fn load_profiles() -> Vec<NetworkProfile> {
    let path = profiles_path();
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_profiles(profiles: &[NetworkProfile]) -> Result<()> {
    let json = serde_json::to_vec_pretty(profiles)?;
    write_atomic(&profiles_path(), &json)
}

#[cfg(not(target_os = "android"))]
pub fn open_path_in_file_manager(path: &Path) -> Result<()> {
    let _ = fs::create_dir_all(path);
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer").arg(path).spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn()?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(path).spawn()?;
    }
    Ok(())
}

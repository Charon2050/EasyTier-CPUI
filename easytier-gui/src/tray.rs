#![cfg(not(any(target_os = "android", target_os = "ios")))]

use std::collections::HashMap;

use cpui::{Bitmap, Waker};
use cpui_desktop::{Tray, TrayEvent, TrayItem, TrayMenu};

use crate::i18n::{Language, tr};
use crate::model::{NetworkProfile, RuntimeNetworkSnapshot};

const TRAY_APP_ID: &str = "cn.easytier.gui";
#[cfg(not(target_os = "macos"))]
const ICON_ACTIVE_PNG: &[u8] = include_bytes!("../icons/tray-active.png");
#[cfg(not(target_os = "macos"))]
const ICON_IDLE_PNG: &[u8] = include_bytes!("../icons/tray-idle.png");
#[cfg(target_os = "macos")]
const ICON_MACOS_TEMPLATE_PNG: &[u8] = include_bytes!("../icons/tray-macos-template.png");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    ToggleWindow,
    ShowWindow,
    ToggleProfile(String),
    StopAll,
    SyncAllRemote,
    Quit,
}

pub struct TrayController {
    tray: Option<Tray>,
    initialized: bool,
    active_icon: Bitmap,
    idle_icon: Bitmap,
    last_signature: String,
    last_active: Option<bool>,
}

impl Default for TrayController {
    fn default() -> Self {
        Self::new()
    }
}

impl TrayController {
    pub fn new() -> Self {
        #[cfg(target_os = "macos")]
        let (active_icon, idle_icon) = {
            let tpl = Bitmap::from_png(ICON_MACOS_TEMPLATE_PNG)
                .unwrap_or_else(|_| fallback_icon([15, 45, 89, 255]));
            (tpl.clone(), tpl)
        };

        #[cfg(not(target_os = "macos"))]
        let (active_icon, idle_icon) = (
            Bitmap::from_png(ICON_ACTIVE_PNG)
                .unwrap_or_else(|_| fallback_icon([16, 185, 129, 255])),
            Bitmap::from_png(ICON_IDLE_PNG).unwrap_or_else(|_| fallback_icon([100, 116, 139, 255])),
        );

        Self {
            tray: None,
            initialized: false,
            active_icon,
            idle_icon,
            last_signature: String::new(),
            last_active: None,
        }
    }

    pub fn is_available(&self) -> bool {
        self.tray.is_some()
    }

    pub fn ensure_initialized(&mut self, waker: Waker) {
        if self.initialized {
            return;
        }
        self.initialized = true;
        match Tray::new(TRAY_APP_ID, &self.idle_icon) {
            Ok(tray) => {
                tray.wake_with(waker);
                tray.set_tooltip("EasyTier");
                self.tray = Some(tray);
            }
            Err(err) => {
                tracing::warn!("system tray unavailable: {err}");
            }
        }
    }

    pub fn sync(
        &mut self,
        lang: Language,
        window_visible: bool,
        profiles: &[NetworkProfile],
        snapshots: &HashMap<String, RuntimeNetworkSnapshot>,
    ) {
        let Some(tray) = self.tray.as_ref() else {
            return;
        };

        let mut running_names = Vec::new();
        let mut sig = format!("{:?}|{window_visible}|", lang);
        let mut has_remote = false;

        for p in profiles {
            let active = snapshots.get(&p.id).is_some_and(|s| s.state.is_active());
            if active {
                running_names.push(p.name.as_str());
            }
            if p.remote.is_some() {
                has_remote = true;
            }
            sig.push_str(&p.id);
            sig.push(':');
            sig.push_str(&p.name);
            sig.push(':');
            sig.push(if active { '1' } else { '0' });
            sig.push('|');
        }

        if sig == self.last_signature {
            return;
        }
        self.last_signature = sig;

        let any_running = !running_names.is_empty();
        if self.last_active != Some(any_running) {
            self.last_active = Some(any_running);
            tray.set_icon(if any_running {
                &self.active_icon
            } else {
                &self.idle_icon
            });
        }

        let tooltip = if any_running {
            let joined = running_names.join(", ");
            match lang {
                Language::ZhCn => format!("EasyTier — 运行中 ({}): {joined}", running_names.len()),
                Language::EnUs => format!("EasyTier — Running ({}): {joined}", running_names.len()),
            }
        } else {
            match lang {
                Language::ZhCn => "EasyTier — 未连接".to_string(),
                Language::EnUs => "EasyTier — Disconnected".to_string(),
            }
        };
        tray.set_tooltip(&tooltip);

        let show_label = if window_visible {
            tr(lang, "隐藏主窗口", "Hide Window")
        } else {
            tr(lang, "显示主窗口", "Show Window")
        };

        let mut menu = TrayMenu::new()
            .item(TrayItem::new("toggle_window", show_label))
            .separator();

        if profiles.is_empty() {
            menu = menu.item(
                TrayItem::new("empty", tr(lang, "暂无网络配置", "No Profiles")).disabled(true),
            );
        } else {
            for p in profiles {
                let active = snapshots.get(&p.id).is_some_and(|s| s.state.is_active());
                let label = if active {
                    match lang {
                        Language::ZhCn => format!("{}  (运行中)", p.name),
                        Language::EnUs => format!("{}  (Running)", p.name),
                    }
                } else {
                    p.name.clone()
                };
                menu = menu.item(TrayItem::new(format!("toggle:{}", p.id), label).checked(active));
            }
        }

        menu = menu.separator();

        if any_running {
            menu = menu.item(TrayItem::new(
                "stop_all",
                tr(lang, "全部停止", "Stop All Networks"),
            ));
        }

        if has_remote {
            menu = menu.item(TrayItem::new(
                "sync_remote",
                tr(lang, "同步所有远程配置", "Sync Remote Configs"),
            ));
        }

        if any_running || has_remote {
            menu = menu.separator();
        }

        menu = menu.item(TrayItem::new(
            "quit",
            tr(lang, "退出 EasyTier", "Quit EasyTier"),
        ));
        tray.set_menu(&menu);
    }

    pub fn poll_actions(&self) -> Vec<TrayAction> {
        let Some(tray) = self.tray.as_ref() else {
            return Vec::new();
        };
        let mut actions = Vec::new();
        for event in tray.events() {
            match event {
                TrayEvent::Clicked => actions.push(TrayAction::ToggleWindow),
                TrayEvent::Menu(id) => {
                    if id == "toggle_window" {
                        actions.push(TrayAction::ToggleWindow);
                    } else if id == "show_window" {
                        actions.push(TrayAction::ShowWindow);
                    } else if id == "stop_all" {
                        actions.push(TrayAction::StopAll);
                    } else if id == "sync_remote" {
                        actions.push(TrayAction::SyncAllRemote);
                    } else if id == "quit" {
                        actions.push(TrayAction::Quit);
                    } else if let Some(pid) = id.strip_prefix("toggle:") {
                        actions.push(TrayAction::ToggleProfile(pid.to_string()));
                    }
                }
                _ => {}
            }
        }
        actions
    }
}

fn fallback_icon(rgba: [u8; 4]) -> Bitmap {
    Bitmap::from_rgba(32, 32, rgba.repeat(32 * 32)).expect("32x32 bitmap")
}

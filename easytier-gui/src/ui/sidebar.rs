use std::collections::HashMap;

use cpui::{Bitmap, IconName, Style, Ui};

use crate::i18n::{Language, tr};
use crate::model::{InstanceRunState, NetworkProfile, RuntimeNetworkSnapshot};
use crate::theme::ThemeMode;
use crate::ui::widgets::status_dot;

pub enum SidebarAction {
    None,
    Select(String),
    ToggleRun(String),
    CreateNew,
    OpenPasteDialog,
    OpenRemoteDialog,
    ImportFile,
    SyncRemote(String),
    Duplicate(String),
    CopyToml(String),
    Delete(String),
    SetTheme(ThemeMode),
    ToggleLanguage,
    OpenSettings,
}

#[allow(clippy::too_many_arguments)]
pub fn render_sidebar(
    ui: &mut Ui<'_>,
    lang: Language,
    logo: &Bitmap,
    theme_mode: ThemeMode,
    profiles: &[NetworkProfile],
    selected_id: Option<&str>,
    snapshots: &HashMap<String, RuntimeNetworkSnapshot>,
    search: &mut String,
) -> SidebarAction {
    let mut action = SidebarAction::None;
    let t = ui.theme();

    let running_count = profiles
        .iter()
        .filter(|p| snapshots.get(&p.id).is_some_and(|s| s.state.is_active()))
        .count();

    ui.column().fill().bg(t.surface).children(|ui| {
        // Brand header
        ui.row()
            .w_fill()
            .px(14)
            .py(14)
            .gap(10)
            .items_center()
            .justify_between()
            .children(|ui| {
                ui.row().gap(10).items_center().children(|ui| {
                    ui.image(logo).w(30).h(30);
                    ui.column().gap(1).children(|ui| {
                        ui.text("EasyTier").font_bold();
                    });
                });

                if running_count > 0 {
                    ui.badge(format!("{running_count}"))
                        .success()
                        .icon(IconName::Wifi);
                }
            });

        // Quick creation toolbar
        ui.row()
            .w_fill()
            .px(12)
            .pb(10)
            .gap(6)
            .items_center()
            .children(|ui| {
                if ui
                    .button(tr(lang, "新建", "New"))
                    .icon(IconName::Plus)
                    .primary()
                    .small()
                    .w_fill()
                    .clicked()
                {
                    action = SidebarAction::CreateNew;
                }
                if ui
                    .button(tr(lang, "粘贴", "Paste"))
                    .icon(IconName::Clipboard)
                    .icon_only()
                    .outline()
                    .small()
                    .tooltip(tr(lang, "粘贴 TOML 配置", "Paste TOML Config"))
                    .clicked()
                {
                    action = SidebarAction::OpenPasteDialog;
                }
                if ui
                    .button(tr(lang, "远程", "Remote"))
                    .icon(IconName::Cloud)
                    .icon_only()
                    .outline()
                    .small()
                    .tooltip(tr(lang, "从远程链接导入", "Import from Remote URL"))
                    .clicked()
                {
                    action = SidebarAction::OpenRemoteDialog;
                }
                #[cfg(not(target_os = "android"))]
                if ui
                    .button(tr(lang, "文件", "File"))
                    .icon(IconName::FolderOpen)
                    .icon_only()
                    .outline()
                    .small()
                    .tooltip(tr(lang, "导入本地 .toml 文件", "Import .toml File"))
                    .clicked()
                {
                    action = SidebarAction::ImportFile;
                }
            });

        // Search box when list grows
        if profiles.len() >= 4 {
            ui.row().w_fill().px(12).pb(8).children(|ui| {
                ui.text_input(search).icon(IconName::Search).placeholder(tr(
                    lang,
                    "搜索配置...",
                    "Filter profiles...",
                ));
            });
        }

        ui.separator();

        // Profile list
        let query = search.trim().to_lowercase();
        ui.scroll().fill().px(8).py(8).gap(4).children(|ui| {
            if profiles.is_empty() {
                ui.column()
                    .w_fill()
                    .py(32)
                    .px(12)
                    .gap(6)
                    .items_center()
                    .children(|ui| {
                        ui.icon(IconName::Layers)
                            .size(24)
                            .text_color(t.muted_foreground);
                        ui.text(tr(lang, "暂无配置", "No Profiles"))
                            .text_sm()
                            .muted();
                    });
            } else {
                for profile in profiles {
                    if !query.is_empty()
                        && !profile.name.to_lowercase().contains(&query)
                        && !profile
                            .network_name_preview()
                            .to_lowercase()
                            .contains(&query)
                    {
                        continue;
                    }

                    let is_selected = selected_id == Some(profile.id.as_str());
                    let snap = snapshots.get(&profile.id);
                    let state = snap
                        .map(|s| s.state.clone())
                        .unwrap_or(InstanceRunState::Stopped);
                    let is_active = state.is_active();
                    let vip = snap
                        .filter(|s| s.state == InstanceRunState::Running)
                        .map(|s| s.virtual_ipv4.as_str())
                        .unwrap_or("");
                    let is_remote = profile.remote.is_some();

                    ui.key(&profile.id, |ui| {
                        let bg = if is_selected {
                            t.accent.alpha(if t.is_dark() { 0.18 } else { 0.10 })
                        } else {
                            t.surface
                        };
                        let border = if is_selected {
                            t.accent.alpha(0.45)
                        } else {
                            t.border.alpha(0.0)
                        };
                        let card_style = Style::row()
                            .w_fill()
                            .px(10)
                            .py(9)
                            .gap(10)
                            .items_center()
                            .bg(bg)
                            .border(1, border)
                            .rounded(t.radius);

                        let mut row_clicked = false;
                        let (_, card_resp) =
                            ui.container(card_style).children_with_response(|ui| {
                                status_dot(ui, &state);

                                ui.column().w_fill().gap(2).children(|ui| {
                                    ui.row().w_fill().gap(4).items_center().children(|ui| {
                                        let title =
                                            ui.text(&profile.name).text_sm().truncate().w_fill();
                                        if is_selected {
                                            title.font_semibold().text_color(t.accent);
                                        } else {
                                            title.font_medium();
                                        }
                                        if is_remote {
                                            ui.icon(IconName::Cloud)
                                                .size(12)
                                                .text_color(t.muted_foreground);
                                        }
                                    });

                                    if !vip.is_empty() {
                                        ui.text(vip).text_sm().mono().muted().truncate();
                                    } else {
                                        let net = profile.network_name_preview();
                                        if !net.is_empty() && net != profile.name {
                                            ui.text(net).text_sm().muted().truncate();
                                        }
                                    }
                                });

                                // Quick inline start/stop power button
                                let power_tip = if is_active {
                                    tr(lang, "停止网络", "Stop Network")
                                } else {
                                    tr(lang, "启动网络", "Start Network")
                                };
                                let pbtn = ui
                                    .button(power_tip)
                                    .icon(IconName::Power)
                                    .icon_only()
                                    .small()
                                    .tooltip(power_tip);
                                let pbtn = if is_active {
                                    pbtn.primary()
                                } else {
                                    pbtn.ghost()
                                };
                                if pbtn.clicked() {
                                    action = SidebarAction::ToggleRun(profile.id.clone());
                                }
                            });

                        if card_resp.clicked() && matches!(action, SidebarAction::None) {
                            row_clicked = true;
                        }
                        if row_clicked {
                            action = SidebarAction::Select(profile.id.clone());
                        }

                        // Right-click context menu on every profile card
                        ui.context_menu(&card_resp).children(|ui| {
                            let run_lbl = if is_active {
                                tr(lang, "停止网络", "Stop")
                            } else {
                                tr(lang, "启动网络", "Start")
                            };
                            if ui.menu_item(run_lbl).icon(IconName::Power).clicked() {
                                action = SidebarAction::ToggleRun(profile.id.clone());
                            }
                            if is_remote
                                && ui
                                    .menu_item(tr(lang, "立即同步远程配置", "Sync Remote Now"))
                                    .icon(IconName::Refresh)
                                    .clicked()
                            {
                                action = SidebarAction::SyncRemote(profile.id.clone());
                            }
                            ui.menu_separator();
                            if ui
                                .menu_item(tr(lang, "复制 TOML", "Copy TOML"))
                                .icon(IconName::Copy)
                                .clicked()
                            {
                                action = SidebarAction::CopyToml(profile.id.clone());
                            }
                            if ui
                                .menu_item(tr(lang, "创建副本", "Duplicate"))
                                .icon(IconName::Files)
                                .clicked()
                            {
                                action = SidebarAction::Duplicate(profile.id.clone());
                            }
                            ui.menu_separator();
                            if ui
                                .menu_item(tr(lang, "删除配置", "Delete"))
                                .icon(IconName::Trash)
                                .danger()
                                .clicked()
                            {
                                action = SidebarAction::Delete(profile.id.clone());
                            }
                        });
                    });
                }
            }
        });

        ui.separator();

        // Sidebar footer: Theme switcher, Language toggle, Settings
        ui.row()
            .w_fill()
            .px(10)
            .py(8)
            .gap(4)
            .items_center()
            .justify_between()
            .children(|ui| {
                // Light / Dark / System quick icons
                ui.row().gap(2).items_center().children(|ui| {
                    for (mode, icon, tip) in [
                        (
                            ThemeMode::Light,
                            IconName::Sun,
                            tr(lang, "浅色主题", "Light Theme"),
                        ),
                        (
                            ThemeMode::Dark,
                            IconName::Moon,
                            tr(lang, "深色主题", "Dark Theme"),
                        ),
                        (
                            ThemeMode::System,
                            IconName::Monitor,
                            tr(lang, "跟随系统主题", "System Theme"),
                        ),
                    ] {
                        let active = theme_mode == mode;
                        let b = ui.button(tip).icon(icon).icon_only().small().tooltip(tip);
                        let b = if active { b.outline() } else { b.ghost() };
                        if b.clicked() {
                            action = SidebarAction::SetTheme(mode);
                        }
                    }
                });

                ui.row().gap(4).items_center().children(|ui| {
                    if ui
                        .button(lang.short_label())
                        .ghost()
                        .small()
                        .tooltip(tr(lang, "切换语言 (中/EN)", "Switch Language"))
                        .clicked()
                    {
                        action = SidebarAction::ToggleLanguage;
                    }
                    if ui
                        .button(tr(lang, "设置", "Settings"))
                        .icon(IconName::Settings)
                        .icon_only()
                        .ghost()
                        .small()
                        .tooltip(tr(lang, "应用设置与关于", "Settings & About"))
                        .clicked()
                    {
                        action = SidebarAction::OpenSettings;
                    }
                });
            });
    });

    action
}

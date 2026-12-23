use cpui::{Bitmap, IconName, Style, Ui};
use easytier::common::config::TomlConfigLoader;

use crate::i18n::{Language, tr};
use crate::model::{AppSettings, UPDATE_INTERVAL_MINS};
use crate::theme::ThemeMode;
use crate::ui::widgets::{field_label, switch_row};

#[derive(Default)]
pub struct PasteDialogState {
    pub name: String,
    pub toml: String,
    pub start_immediately: bool,
    pub error: Option<String>,
}

pub struct RemoteImportDialogState {
    pub name: String,
    pub url: String,
    pub auto_update: bool,
    pub interval_idx: usize,
    pub restart_on_change: bool,
    pub start_immediately: bool,
    pub fetching_request_id: Option<u64>,
    pub error: Option<String>,
}

impl Default for RemoteImportDialogState {
    fn default() -> Self {
        Self {
            name: String::new(),
            url: String::new(),
            auto_update: true,
            interval_idx: 2,
            restart_on_change: true,
            start_immediately: false,
            fetching_request_id: None,
            error: None,
        }
    }
}

pub enum DialogOutcome {
    None,
    ConfirmPaste {
        name: String,
        toml: String,
        start_immediately: bool,
    },
    SubmitRemoteFetch {
        url: String,
    },
    SaveSettings,
    OpenLogDir,
    #[cfg(not(target_os = "android"))]
    InstallService,
    #[cfg(not(target_os = "android"))]
    UninstallService,
}

pub fn render_paste_dialog(
    ui: &mut Ui<'_>,
    lang: Language,
    state: &mut PasteDialogState,
) -> DialogOutcome {
    let mut outcome = DialogOutcome::None;
    let t = ui.theme();

    ui.dialog("paste_config")
        .title(tr(lang, "粘贴 EasyTier 配置", "Paste EasyTier Config"))
        .children(|ui| {
            ui.column().w_fill().gap(12).children(|ui| {
                ui.column().w_fill().gap(6).children(|ui| {
                    field_label(
                        ui,
                        "paste_name",
                        tr(lang, "配置名称 (可选)", "Profile Name (Optional)"),
                        Some(tr(
                            lang,
                            "留空将自动从 TOML 的 network_name 或 instance_name 提取",
                            "Leave empty to infer from TOML network_name or instance_name",
                        )),
                    );
                    ui.text_input(&mut state.name)
                        .placeholder(tr(lang, "自动识别", "Auto detect"));
                });

                ui.column().w_fill().gap(6).children(|ui| {
                    ui.row()
                        .w_fill()
                        .justify_between()
                        .items_center()
                        .children(|ui| {
                            field_label(
                                ui,
                                "paste_toml",
                                tr(lang, "TOML 配置内容", "TOML Configuration"),
                                Some(tr(
                                    lang,
                                    "粘贴完整的 EasyTier TOML 配置文件内容",
                                    "Paste a complete EasyTier TOML configuration",
                                )),
                            );
                            if ui
                                .button(tr(lang, "从剪贴板读取", "Read Clipboard"))
                                .icon(IconName::Clipboard)
                                .ghost()
                                .small()
                                .clicked()
                                && let Some(text) = ui.clipboard_text() {
                                    state.toml = text;
                                    state.error = TomlConfigLoader::new_from_str(&state.toml)
                                        .err()
                                        .map(|e| e.to_string());
                                }
                        });

                    if ui
                        .text_input(&mut state.toml)
                        .multiline(10)
                        .placeholder(
                            "instance_name = \"my-net\"\ndhcp = true\n\n[network_identity]\nnetwork_name = \"...\"\nnetwork_secret = \"...\"",
                        )
                        .changed()
                    {
                        state.error = if state.toml.trim().is_empty() {
                            None
                        } else {
                            TomlConfigLoader::new_from_str(&state.toml)
                                .err()
                                .map(|e| e.to_string())
                        };
                    }

                    if let Some(ref err) = state.error {
                        ui.text(err).text_sm().text_color(t.danger);
                    }
                });

                ui.checkbox(
                    &mut state.start_immediately,
                    tr(lang, "导入后立即启动", "Start immediately after import"),
                );

                ui.row()
                    .w_fill()
                    .justify_end()
                    .gap(8)
                    .pt(4)
                    .children(|ui| {
                        if ui.button(tr(lang, "取消", "Cancel")).outline().clicked() {
                            ui.close_dialog("paste_config");
                        }
                        let can_import = !state.toml.trim().is_empty() && state.error.is_none();
                        if ui
                            .button(tr(lang, "导入配置", "Import"))
                            .icon(IconName::Check)
                            .primary()
                            .disabled(!can_import)
                            .clicked()
                        {
                            outcome = DialogOutcome::ConfirmPaste {
                                name: state.name.clone(),
                                toml: state.toml.clone(),
                                start_immediately: state.start_immediately,
                            };
                            ui.close_dialog("paste_config");
                        }
                    });
            });
        });

    outcome
}

pub fn render_remote_import_dialog(
    ui: &mut Ui<'_>,
    lang: Language,
    state: &mut RemoteImportDialogState,
) -> DialogOutcome {
    let mut outcome = DialogOutcome::None;
    let t = ui.theme();
    let busy = state.fetching_request_id.is_some();

    ui.dialog("remote_import")
        .title(tr(lang, "从远程链接导入配置", "Import from Remote URL"))
        .children(|ui| {
            ui.column().w_fill().gap(12).children(|ui| {
                ui.column().w_fill().gap(6).children(|ui| {
                    field_label(
                        ui,
                        "rem_url",
                        tr(lang, "配置文件链接 (HTTP/HTTPS)", "Config URL (HTTP/HTTPS)"),
                        Some(tr(
                            lang,
                            "支持直链 TOML 配置文件地址（如 GitHub Raw、对象存储、自建订阅接口）",
                            "Direct HTTP/HTTPS URL returning a valid EasyTier TOML file",
                        )),
                    );
                    ui.text_input(&mut state.url)
                        .placeholder("https://example.com/easytier.toml")
                        .disabled(busy);
                });

                ui.column().w_fill().gap(6).children(|ui| {
                    field_label(
                        ui,
                        "rem_name",
                        tr(lang, "配置名称 (可选)", "Profile Name (Optional)"),
                        Some(tr(
                            lang,
                            "留空自动使用配置内的网络名称",
                            "Leave blank to infer from the downloaded configuration",
                        )),
                    );
                    ui.text_input(&mut state.name)
                        .placeholder(tr(lang, "自动识别", "Auto detect"))
                        .disabled(busy);
                });

                switch_row(
                    ui,
                    "rem_auto",
                    &mut state.auto_update,
                    tr(lang, "启用定时自动更新", "Enable Auto-Update"),
                    tr(
                        lang,
                        "在后台按设定间隔自动检查并更新远程配置文件",
                        "Automatically check and update the configuration in the background",
                    ),
                );

                if state.auto_update {
                    ui.row()
                        .w_fill()
                        .gap(12)
                        .items_center()
                        .justify_between()
                        .children(|ui| {
                            ui.text(tr(lang, "更新频率", "Interval")).text_sm();
                            let opts: [(usize, &str); 6] = [
                                (0, tr(lang, "每 15 分钟", "15 min")),
                                (1, tr(lang, "每 30 分钟", "30 min")),
                                (2, tr(lang, "每 1 小时", "1 hour")),
                                (3, tr(lang, "每 6 小时", "6 hours")),
                                (4, tr(lang, "每 12 小时", "12 hours")),
                                (5, tr(lang, "每 24 小时", "24 hours")),
                            ];
                            ui.select(&mut state.interval_idx, &opts)
                                .w(160)
                                .disabled(busy);
                        });

                    switch_row(
                        ui,
                        "rem_restart",
                        &mut state.restart_on_change,
                        tr(lang, "更新后自动重启运行中的网络", "Auto-Restart on Change"),
                        tr(
                            lang,
                            "远程内容有变化且该配置处于启用状态时自动重载",
                            "Reload the running network automatically when remote content changes",
                        ),
                    );
                }

                ui.checkbox(
                    &mut state.start_immediately,
                    tr(lang, "导入后立即启动", "Start immediately after import"),
                );

                if let Some(ref err) = state.error {
                    ui.text(err).text_sm().text_color(t.danger);
                }

                ui.row().w_fill().justify_end().gap(8).pt(4).children(|ui| {
                    if busy {
                        ui.spinner().size(16);
                    }
                    if ui
                        .button(tr(lang, "取消", "Cancel"))
                        .outline()
                        .disabled(busy)
                        .clicked()
                    {
                        ui.close_dialog("remote_import");
                    }
                    let valid_url = state.url.trim().starts_with("http://")
                        || state.url.trim().starts_with("https://");
                    if ui
                        .button(if busy {
                            tr(lang, "下载校验中...", "Fetching...")
                        } else {
                            tr(lang, "拉取并导入", "Fetch & Import")
                        })
                        .icon(IconName::Cloud)
                        .primary()
                        .disabled(busy || !valid_url)
                        .clicked()
                    {
                        state.error = None;
                        outcome = DialogOutcome::SubmitRemoteFetch {
                            url: state.url.trim().to_string(),
                        };
                    }
                });
            });
        });

    let _ = UPDATE_INTERVAL_MINS;
    outcome
}

pub fn render_settings_dialog(
    ui: &mut Ui<'_>,
    lang: Language,
    logo: &Bitmap,
    settings: &mut AppSettings,
    service_status: &str,
) -> DialogOutcome {
    let mut outcome = DialogOutcome::None;
    let _ = service_status;
    let t = ui.theme();

    ui.dialog("app_settings")
        .title(tr(lang, "应用设置", "Settings"))
        .children(|ui| {
            ui.column().w_fill().gap(14).children(|ui| {
                // Appearance
                ui.row()
                    .w_fill()
                    .justify_between()
                    .items_center()
                    .children(|ui| {
                        ui.text(tr(lang, "主题外观", "Appearance"))
                            .text_sm()
                            .font_medium();
                        let mut mode_idx = match settings.theme_mode {
                            ThemeMode::System => 0,
                            ThemeMode::Light => 1,
                            ThemeMode::Dark => 2,
                        };
                        if ui.segmented(&mut mode_idx).small().children(|g| {
                            g.item(0, tr(lang, "跟随系统", "System"));
                            g.item(1, tr(lang, "浅色", "Light"));
                            g.item(2, tr(lang, "深色", "Dark"));
                        }) {
                            settings.theme_mode = match mode_idx {
                                1 => ThemeMode::Light,
                                2 => ThemeMode::Dark,
                                _ => ThemeMode::System,
                            };
                            outcome = DialogOutcome::SaveSettings;
                        }
                    });

                // Language
                ui.row()
                    .w_fill()
                    .justify_between()
                    .items_center()
                    .children(|ui| {
                        ui.text(tr(lang, "界面语言", "Language"))
                            .text_sm()
                            .font_medium();
                        let mut lang_idx = match settings.language {
                            Language::ZhCn => 0,
                            Language::EnUs => 1,
                        };
                        if ui.segmented(&mut lang_idx).small().children(|g| {
                            g.item(0, "简体中文");
                            g.item(1, "English");
                        }) {
                            settings.language = if lang_idx == 1 {
                                Language::EnUs
                            } else {
                                Language::ZhCn
                            };
                            outcome = DialogOutcome::SaveSettings;
                        }
                    });

                // Close to tray (desktop)
                #[cfg(not(target_os = "android"))]
                if switch_row(
                    ui,
                    "close_to_tray",
                    &mut settings.close_to_tray,
                    tr(lang, "关闭窗口时最小化到系统托盘", "Minimize to Tray on Close"),
                    tr(
                        lang,
                        "关闭主窗口后保持虚拟网络在后台运行，可右键任务栏图标快速启停配置",
                        "Keep mesh networks running in the background; right-click the tray icon to toggle profiles",
                    ),
                ) {
                    outcome = DialogOutcome::SaveSettings;
                }

                ui.separator();

                // Log level & log dir
                ui.row()
                    .w_fill()
                    .justify_between()
                    .items_center()
                    .children(|ui| {
                        field_label(
                            ui,
                            "log_level",
                            tr(lang, "日志级别", "Log Level"),
                            Some(tr(
                                lang,
                                "控制写入本地日志文件的详细程度",
                                "Verbosity level for local EasyTier diagnostic log files",
                            )),
                        );
                        let levels = [
                            (0_usize, "off"),
                            (1, "warn"),
                            (2, "info"),
                            (3, "debug"),
                            (4, "trace"),
                        ];
                        let mut idx = levels
                            .iter()
                            .position(|(_, l)| *l == settings.log_level.as_str())
                            .unwrap_or(2);
                        ui.row().gap(6).items_center().children(|ui| {
                            if ui.select(&mut idx, &levels).w(104).changed() {
                                settings.log_level = levels[idx].1.to_string();
                                outcome = DialogOutcome::SaveSettings;
                            }
                            #[cfg(not(target_os = "android"))]
                            if ui
                                .button(tr(lang, "日志目录", "Logs"))
                                .icon(IconName::FolderOpen)
                                .outline()
                                .small()
                                .clicked()
                            {
                                outcome = DialogOutcome::OpenLogDir;
                            }
                        });
                    });

                // System Service (Desktop)
                #[cfg(not(target_os = "android"))]
                {
                    ui.separator();
                    ui.row()
                        .w_fill()
                        .justify_between()
                        .items_center()
                        .children(|ui| {
                            ui.row().gap(8).items_center().children(|ui| {
                                field_label(
                                    ui,
                                    "sys_svc",
                                    tr(lang, "开机系统服务", "System Service"),
                                    Some(tr(
                                        lang,
                                        "将 EasyTier 注册为系统后台守护服务，实现开机自动组网",
                                        "Register EasyTier as an OS daemon service for boot-time networking",
                                    )),
                                );
                                ui.badge(service_status);
                            });
                            ui.row().gap(6).children(|ui| {
                                if service_status == "NotInstalled" || service_status == "Unknown" {
                                    if ui
                                        .button(tr(lang, "安装服务", "Install"))
                                        .outline()
                                        .small()
                                        .clicked()
                                    {
                                        outcome = DialogOutcome::InstallService;
                                    }
                                } else if ui
                                    .button(tr(lang, "卸载服务", "Uninstall"))
                                    .outline()
                                    .small()
                                    .clicked()
                                {
                                    outcome = DialogOutcome::UninstallService;
                                }
                            });
                        });
                }

                ui.separator();

                // About banner with new Logo
                let about_style = Style::row()
                    .w_fill()
                    .p(12)
                    .gap(12)
                    .items_center()
                    .bg(t.muted)
                    .rounded(t.radius);
                ui.container(about_style).children(|ui| {
                    ui.image(logo).w(40).h(40);
                    ui.column().gap(2).children(|ui| {
                        ui.text(format!("EasyTier CPUI  v{}", easytier::VERSION))
                            .font_semibold();
                        ui.text("Pure Rust · Tokio · CPUI · LGPL-3.0")
                            .text_sm()
                            .muted();
                    });
                });

                ui.row().w_fill().justify_end().children(|ui| {
                    if ui.button(tr(lang, "完成", "Done")).primary().clicked() {
                        ui.close_dialog("app_settings");
                    }
                });
            });
        });

    outcome
}

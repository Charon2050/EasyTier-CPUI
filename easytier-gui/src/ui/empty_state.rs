use cpui::{Bitmap, IconName, Style, Ui};

use crate::i18n::{Language, tr};
use crate::ui::widgets::help_tip;

pub enum EmptyAction {
    None,
    CreateNew,
    OpenPasteDialog,
    OpenRemoteDialog,
    ImportFile,
}

pub fn render_empty_state(
    ui: &mut Ui<'_>,
    lang: Language,
    logo: &Bitmap,
    narrow: bool,
) -> EmptyAction {
    let mut action = EmptyAction::None;

    ui.scroll().fill().children(|ui| {
        ui.column()
            .w_fill()
            .p(if narrow { 20 } else { 40 })
            .gap(28)
            .items_center()
            .children(|ui| {
                // Hero brand badge
                ui.column()
                    .w_fill()
                    .max_w(640)
                    .pt(if narrow { 24 } else { 52 })
                    .gap(14)
                    .items_center()
                    .children(|ui| {
                        ui.image(logo).w(76).h(76);
                        ui.title(tr(lang, "欢迎使用 EasyTier", "Welcome to EasyTier"));
                    });

                // Primary onboarding cards
                let card_min_w = if narrow { 240 } else { 196 };
                ui.grid(card_min_w)
                    .w_fill()
                    .max_w(680)
                    .gap(14)
                    .children(|ui| {
                        if action_card(
                            ui,
                            "empty_new",
                            IconName::PlusCircle,
                            tr(lang, "新建配置", "New Profile"),
                            tr(
                                lang,
                                "从推荐默认参数创建一个新的 EasyTier 虚拟网络配置",
                                "Create a new EasyTier mesh network configuration with sensible defaults",
                            ),
                            true,
                        ) {
                            action = EmptyAction::CreateNew;
                        }
                        if action_card(
                            ui,
                            "empty_paste",
                            IconName::Clipboard,
                            tr(lang, "粘贴配置", "Paste Config"),
                            tr(
                                lang,
                                "从剪贴板直接粘贴完整的 EasyTier TOML 配置内容并校验导入",
                                "Paste and validate an existing EasyTier TOML configuration from clipboard",
                            ),
                            false,
                        ) {
                            action = EmptyAction::OpenPasteDialog;
                        }
                        if action_card(
                            ui,
                            "empty_remote",
                            IconName::Cloud,
                            tr(lang, "远程链接导入", "Remote URL"),
                            tr(
                                lang,
                                "通过 HTTP/HTTPS 链接导入远程 TOML 配置，并支持按周期定时自动同步更新",
                                "Import a remote TOML file via HTTP/HTTPS with scheduled automatic updates",
                            ),
                            false,
                        ) {
                            action = EmptyAction::OpenRemoteDialog;
                        }
                    });

                // Desktop file import button
                #[cfg(not(target_os = "android"))]
                ui.row().gap(10).items_center().children(|ui| {
                    if ui
                        .button(tr(lang, "从本地 .toml 文件导入", "Import Local .toml File"))
                        .icon(IconName::FolderOpen)
                        .outline()
                        .clicked()
                    {
                        action = EmptyAction::ImportFile;
                    }
                });
            });
    });

    action
}

fn action_card(
    ui: &mut Ui<'_>,
    id: &str,
    icon: IconName,
    title: &str,
    help: &str,
    primary: bool,
) -> bool {
    let t = ui.theme();
    let accent_tint = t.accent.alpha(if t.is_dark() { 0.16 } else { 0.08 });
    let style = Style::column()
        .w_fill()
        .p(18)
        .gap(14)
        .bg(t.surface)
        .border(
            1,
            if primary {
                t.accent.alpha(0.55)
            } else {
                t.border
            },
        )
        .rounded(t.radius_lg);

    let mut clicked = false;
    ui.container(style).children(|ui| {
        ui.row()
            .w_fill()
            .justify_between()
            .items_center()
            .children(|ui| {
                ui.container(
                    Style::row()
                        .w(40)
                        .h(40)
                        .justify_center()
                        .items_center()
                        .bg(accent_tint)
                        .rounded(t.radius),
                )
                .children(|ui| {
                    ui.icon(icon).size(20).text_color(t.accent);
                });
                help_tip(ui, id, help);
            });

        ui.text(title).font_semibold();

        let btn = ui.button(title).w_fill().small();
        let btn = if primary {
            btn.primary()
        } else {
            btn.outline()
        };
        if btn.clicked() {
            clicked = true;
        }
    });
    clicked
}

use std::hash::Hash;

use chrono::{Local, TimeZone};
use cpui::{Align, Color, IconName, Rect, Side, Sizing, Style, Tone, Ui};

use crate::i18n::{Language, tr};
use crate::model::InstanceRunState;

/// Subtle `?` question-mark help button: shows a hover tooltip on desktop
/// and opens a clean popover on click/tap (touch friendly). Replaces small
/// explanatory captions across the entire UI.
pub fn help_tip(ui: &mut Ui<'_>, id: impl Hash, text: &str) {
    ui.key(("help_tip", id), |ui| {
        let t = ui.theme();
        let btn = ui
            .button("?")
            .icon(IconName::Help)
            .icon_only()
            .ghost()
            .small()
            .tooltip(text)
            .response();
        ui.popover(&btn)
            .side(Side::Top)
            .align(Align::Center)
            .w(280)
            .children(|ui| {
                ui.text(text).text_sm().text_color(t.foreground);
            });
    });
}

/// Renders a crisp field label with an optional hover `?` help tooltip.
pub fn field_label(ui: &mut Ui<'_>, id: impl Hash, label: &str, help: Option<&str>) {
    ui.row().w_fill().gap(4).items_center().children(|ui| {
        ui.text(label).text_sm().font_medium();
        if let Some(tip) = help {
            help_tip(ui, id, tip);
        }
    });
}

/// Renders a clean section heading row with icon and optional `?` tooltip.
pub fn section_title(
    ui: &mut Ui<'_>,
    id: impl Hash,
    icon: IconName,
    title: &str,
    help: Option<&str>,
) {
    let t = ui.theme();
    ui.row().w_fill().gap(8).items_center().children(|ui| {
        ui.icon(icon).size(16).text_color(t.accent);
        ui.text(title).font_semibold();
        if let Some(tip) = help {
            help_tip(ui, id, tip);
        }
    });
}

/// Renders a toggle switch row with a `?` help icon instead of small helper text.
pub fn switch_row(
    ui: &mut Ui<'_>,
    id: impl Hash,
    value: &mut bool,
    label: &str,
    help: &str,
) -> bool {
    let mut changed = false;
    ui.key(("sw", id), |ui| {
        ui.row()
            .w_fill()
            .py(4)
            .gap(8)
            .items_center()
            .justify_between()
            .children(|ui| {
                ui.row().gap(4).items_center().children(|ui| {
                    ui.text(label).text_sm();
                    help_tip(ui, label, help);
                });
                if ui.switch(value, "").aria_label(label).changed() {
                    changed = true;
                }
            });
    });
    changed
}

/// Crisp status dot drawn with `ui.canvas`.
pub fn status_dot(ui: &mut Ui<'_>, state: &InstanceRunState) {
    let t = ui.theme();
    let color = match state {
        InstanceRunState::Running => t.success,
        InstanceRunState::Starting => t.warning,
        InstanceRunState::Error(_) => t.danger,
        InstanceRunState::Stopped => t.muted_foreground.alpha(0.45),
    };
    let halo = matches!(
        state,
        InstanceRunState::Running | InstanceRunState::Starting
    );
    ui.canvas(12, 12).paint(move |p| {
        if halo {
            p.rounded(Rect::new(0.0, 0.0, 12.0, 12.0), 6.0, color.alpha(0.24));
        }
        p.rounded(Rect::new(2.5, 2.5, 7.0, 7.0), 3.5, color);
    });
}

/// Metric KPI card used in the live connection info dashboard.
pub fn metric_card(
    ui: &mut Ui<'_>,
    icon: IconName,
    label: &str,
    value: &str,
    accent: Color,
    copy_text: Option<&str>,
    copy_tooltip: Option<&str>,
) {
    let t = ui.theme();
    let card_style = Style::column()
        .w_fill()
        .p(14)
        .gap(8)
        .bg(t.surface)
        .border(1, t.border)
        .rounded(t.radius_lg);
    ui.container(card_style).children(|ui| {
        ui.row()
            .w_fill()
            .h(24)
            .justify_between()
            .items_center()
            .children(|ui| {
                ui.row().gap(6).items_center().children(|ui| {
                    ui.icon(icon).size(15).text_color(accent);
                    ui.text(label).text_sm().muted();
                });
                if let Some(copy_val) = copy_text
                    && !copy_val.is_empty()
                {
                    let tip = copy_tooltip.unwrap_or("Copy");
                    if ui
                        .button(tip)
                        .icon(IconName::Copy)
                        .icon_only()
                        .ghost()
                        .small()
                        .tooltip(tip)
                        .clicked()
                    {
                        ui.copy_text(copy_val);
                        ui.toast(copy_val.to_string()).success();
                    }
                }
            });
        ui.text(if value.is_empty() { "-" } else { value })
            .font_semibold()
            .mono()
            .truncate()
            .w_fill();
    });
}

/// Returns status badge label and tone.
pub fn state_badge_info(lang: Language, state: &InstanceRunState) -> (&'static str, Tone) {
    match state {
        InstanceRunState::Running => (tr(lang, "已连接", "Connected"), Tone::Success),
        InstanceRunState::Starting => (tr(lang, "连接中", "Connecting"), Tone::Warning),
        InstanceRunState::Error(_) => (tr(lang, "异常", "Error"), Tone::Danger),
        InstanceRunState::Stopped => (tr(lang, "未启用", "Stopped"), Tone::Neutral),
    }
}

/// Card container helper with consistent surface elevation.
pub fn surface_card(ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>)) {
    let t = ui.theme();
    let style = Style::column()
        .w_fill()
        .p(16)
        .gap(12)
        .bg(t.surface)
        .border(1, t.border)
        .rounded(t.radius_lg);
    ui.container(style).children(body);
}

/// Formats byte count into human-readable units.
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Formats a Unix timestamp into a compact local timestamp string.
pub fn format_timestamp(unix: Option<i64>, lang: Language) -> String {
    match unix.and_then(|ts| Local.timestamp_opt(ts, 0).single()) {
        Some(dt) => dt.format("%m-%d %H:%M").to_string(),
        None => tr(lang, "从未同步", "Never").to_string(),
    }
}

/// Spacer that takes fixed sizing cleanly.
#[allow(dead_code)]
pub fn h_fill_row_style() -> Style {
    Style::row().w(Sizing::FILL)
}

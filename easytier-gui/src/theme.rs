use cpui::{Appearance, Color, Theme};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn to_appearance(self) -> Appearance {
        match self {
            Self::System => Appearance::System,
            Self::Light => Appearance::Light,
            Self::Dark => Appearance::Dark,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }
}

/// Brand-harmonized Light theme: soft cool-gray canvas with clean bright cards (no heavy borders).
pub fn light_theme() -> Theme {
    Theme {
        background: Color::hex(0xedf0f5),
        foreground: Color::hex(0x0f172a),
        surface: Color::hex(0xffffff),
        muted: Color::hex(0xf2f4f8),
        muted_foreground: Color::hex(0x64748b),
        border: Color::hex(0xe2e7f0),
        border_strong: Color::hex(0xcbd5e1),
        accent: Color::hex(0x164486),
        accent_hover: Color::hex(0x0f2d59),
        accent_active: Color::hex(0x0a1f3d),
        accent_foreground: Color::hex(0xffffff),
        secondary: Color::hex(0xe6ebf3),
        secondary_foreground: Color::hex(0x0f172a),
        danger: Color::hex(0xdc2626),
        danger_hover: Color::hex(0xb91c1c),
        danger_active: Color::hex(0x991b1b),
        danger_foreground: Color::hex(0xffffff),
        success: Color::hex(0x10b981),
        success_foreground: Color::hex(0x064e3b),
        warning: Color::hex(0xd97706),
        warning_foreground: Color::hex(0x78350f),
        ring: Color::hex(0x164486).alpha(0.28),
        shadow: Color::hex(0x0f172a).alpha(0.06),
        scrim: Color::hex(0x0f172a).alpha(0.36),
        tooltip: Color::hex(0x0f172a),
        tooltip_foreground: Color::hex(0xf8fafc),
        selection: Color::hex(0x164486).alpha(0.20),
        radius_sm: 6.0,
        radius: 8.0,
        radius_lg: 12.0,
        ..Theme::light()
    }
}

/// Brand-harmonized Dark theme: mid-dark charcoal-gray canvas with deeper obsidian cards (no heavy borders).
pub fn dark_theme() -> Theme {
    Theme {
        background: Color::hex(0x1e232c),
        foreground: Color::hex(0xf1f5f9),
        surface: Color::hex(0x12161d),
        muted: Color::hex(0x1b212b),
        muted_foreground: Color::hex(0x94a3b8),
        border: Color::hex(0x283040),
        border_strong: Color::hex(0x3a465c),
        accent: Color::hex(0x4c8bf5),
        accent_hover: Color::hex(0x69a0ff),
        accent_active: Color::hex(0x3b76db),
        accent_foreground: Color::hex(0x08101c),
        secondary: Color::hex(0x252c38),
        secondary_foreground: Color::hex(0xf1f5f9),
        danger: Color::hex(0xf87171),
        danger_hover: Color::hex(0xfca5a5),
        danger_active: Color::hex(0xef4444),
        danger_foreground: Color::hex(0x180909),
        success: Color::hex(0x34d399),
        success_foreground: Color::hex(0x022c22),
        warning: Color::hex(0xfbbf24),
        warning_foreground: Color::hex(0x451a03),
        ring: Color::hex(0x4c8bf5).alpha(0.42),
        shadow: Color::hex(0x000000).alpha(0.42),
        scrim: Color::hex(0x000000).alpha(0.65),
        tooltip: Color::hex(0xf1f5f9),
        tooltip_foreground: Color::hex(0x0f172a),
        selection: Color::hex(0x4c8bf5).alpha(0.35),
        radius_sm: 6.0,
        radius: 8.0,
        radius_lg: 12.0,
        ..Theme::dark()
    }
}

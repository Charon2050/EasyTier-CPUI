use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    ZhCn,
    EnUs,
}

impl Language {
    pub fn detect() -> Self {
        let locale = sys_locale::get_locale().unwrap_or_default().to_lowercase();
        if locale.starts_with("zh") {
            Self::ZhCn
        } else {
            Self::EnUs
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::ZhCn => Self::EnUs,
            Self::EnUs => Self::ZhCn,
        }
    }

    pub fn cpui_locale(self) -> cpui::Locale {
        match self {
            Self::ZhCn => cpui::Locale::zh_cn(),
            Self::EnUs => cpui::Locale::en(),
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::ZhCn => "中",
            Self::EnUs => "EN",
        }
    }
}

/// Returns the localized string for `lang`.
#[inline]
pub fn tr(lang: Language, zh: &'static str, en: &'static str) -> &'static str {
    match lang {
        Language::ZhCn => zh,
        Language::EnUs => en,
    }
}

use gpui::Hsla;

use crate::model::markdown_preview::AlertKind;
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_base::theme::UiColors;

impl AlertKind {
    pub(in crate::model::markdown_preview) fn from_marker(text: &str) -> Option<Self> {
        let inner = text.trim().strip_prefix("[!")?.strip_suffix(']')?;
        Some(match inner.to_ascii_uppercase().as_str() {
            "NOTE" => AlertKind::Note,
            "TIP" => AlertKind::Tip,
            "IMPORTANT" => AlertKind::Important,
            "WARNING" => AlertKind::Warning,
            "CAUTION" => AlertKind::Caution,
            _ => return None,
        })
    }

    pub fn title(self) -> &'static str {
        match self {
            AlertKind::Note => tr("Note"),
            AlertKind::Tip => tr("Tip"),
            AlertKind::Important => tr("Important"),
            AlertKind::Warning => tr("Warning"),
            AlertKind::Caution => tr("Caution"),
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            AlertKind::Note => IconName::Info,
            AlertKind::Tip => IconName::Bulb,
            AlertKind::Important => IconName::Sparkle,
            AlertKind::Warning => IconName::Warning,
            AlertKind::Caution => IconName::Error,
        }
    }

    pub fn color(self, ui: &UiColors) -> Hsla {
        match self {
            AlertKind::Note => ui.info,
            AlertKind::Tip => ui.success,
            AlertKind::Important => ui.violet,
            AlertKind::Warning => ui.warning,
            AlertKind::Caution => ui.error,
        }
    }
}

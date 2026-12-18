use gpui::Hsla;

use crate::base::icons::IconName;
use crate::base::theme::UiColors;
use crate::editor::ui::markdown_preview::AlertKind;
use crate::i18n::tr;

impl AlertKind {
    pub(in crate::editor::ui::markdown_preview) fn from_marker(text: &str) -> Option<Self> {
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

    pub(in crate::editor::ui::markdown_preview) fn title(self) -> &'static str {
        match self {
            AlertKind::Note => tr("Note"),
            AlertKind::Tip => tr("Tip"),
            AlertKind::Important => tr("Important"),
            AlertKind::Warning => tr("Warning"),
            AlertKind::Caution => tr("Caution"),
        }
    }

    pub(in crate::editor::ui::markdown_preview) fn icon(self) -> IconName {
        match self {
            AlertKind::Note => IconName::Info,
            AlertKind::Tip => IconName::Bulb,
            AlertKind::Important => IconName::Sparkle,
            AlertKind::Warning => IconName::Warning,
            AlertKind::Caution => IconName::Error,
        }
    }

    pub(in crate::editor::ui::markdown_preview) fn color(self, ui: &UiColors) -> Hsla {
        match self {
            AlertKind::Note => ui.info,
            AlertKind::Tip => ui.success,
            AlertKind::Important => ui.violet,
            AlertKind::Warning => ui.warning,
            AlertKind::Caution => ui.error,
        }
    }
}

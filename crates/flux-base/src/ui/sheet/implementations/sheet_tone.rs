use gpui::Hsla;

use crate::theme::UiColors;
use crate::ui::sheet::SheetTone;

impl SheetTone {
    pub(in crate::ui::sheet) fn color(self, ui: UiColors) -> Hsla {
        match self {
            Self::Action => ui.accent_text,
            Self::Question => ui.warning,
            Self::Error => ui.error,
        }
    }
}

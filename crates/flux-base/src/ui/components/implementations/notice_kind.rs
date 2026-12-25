use gpui::Hsla;

use crate::icons::IconName;
use crate::theme::UiColors;
use crate::ui::components::NoticeKind;

impl NoticeKind {
    pub(in crate::ui::components) fn look(self, ui: UiColors) -> (IconName, Hsla) {
        match self {
            NoticeKind::Info => (IconName::Info, ui.accent),
            NoticeKind::Warning => (IconName::Warning, ui.warning),
            NoticeKind::Error => (IconName::Error, ui.error),
        }
    }
}

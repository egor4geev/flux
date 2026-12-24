use flux_git::RefKind;
use gpui::Hsla;

use crate::ui::rows::ChipKind;
use flux_base::icons::IconName;
use flux_base::theme::UiColors;

impl ChipKind {
    /// The kind of a ref; `current` — the branch is checked out.
    pub(crate) fn of(kind: RefKind, current: bool) -> Self {
        match kind {
            RefKind::Local if current => Self::Current,
            RefKind::Local => Self::Local,
            RefKind::Remote => Self::Remote,
            RefKind::Tag => Self::Tag,
        }
    }

    /// The icon, the fill, the color of the text on it.
    pub(in crate::ui::rows) fn look(self, ui: UiColors) -> (IconName, Hsla, Hsla) {
        match self {
            Self::Current => (IconName::Branch, ui.accent, ui.accent_label()),
            Self::Local => (IconName::Branch, UiColors::tint(ui.green, 0.16), ui.green),
            Self::Remote => (IconName::Branch, ui.pressed, ui.text_soft),
            Self::Tag => (IconName::Tag, UiColors::tint(ui.amber, 0.16), ui.amber),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_local_branch_can_be_the_current_one() {
        assert_eq!(ChipKind::of(RefKind::Local, true), ChipKind::Current);
        assert_eq!(ChipKind::of(RefKind::Local, false), ChipKind::Local);
        assert_eq!(ChipKind::of(RefKind::Remote, true), ChipKind::Remote);
        assert_eq!(ChipKind::of(RefKind::Tag, false), ChipKind::Tag);
    }
}

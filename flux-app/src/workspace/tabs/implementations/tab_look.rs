use gpui::Hsla;

use crate::base::theme::UiColors;
use crate::workspace::tabs::TabLook;

impl From<bool> for TabLook {
    /// For a tab that knows only whether it is the active one.
    fn from(active: bool) -> Self {
        match active {
            true => TabLook::Active,
            false => TabLook::Behind,
        }
    }
}

impl TabLook {
    /// The tab is in sight in its area.
    pub(in crate::workspace) fn in_sight(self) -> bool {
        self != TabLook::Behind
    }

    /// The color of the tab's name.
    pub(in crate::workspace) fn text(self, ui: UiColors) -> Hsla {
        match self {
            TabLook::Active => ui.accent_text,
            TabLook::Shown => ui.foreground,
            TabLook::Behind => ui.text_muted,
        }
    }
}

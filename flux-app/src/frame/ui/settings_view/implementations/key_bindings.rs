use gpui::{App, KeyBinding, actions};

use crate::app::memory_settings::ShowMemoryReport;
use crate::base::params::{FocusNext, FocusPrevious};
use crate::frame::actions::ConfirmMembership;
use crate::frame::model::settings_view::Section;
use crate::frame::ui::settings_view::open_in_active_window;

actions!(
    settings,
    [
        Toggle,
        Dismiss,
        About,
        /// To the search field.
        Find,
        /// ↑ and ↓ in the sidebar and the search field: the pages, the answers of the search.
        NextRow,
        PreviousRow,
        /// The chosen answer on its page.
        OpenRow,
        /// ← and →: the group of the open page.
        FoldGroup,
        UnfoldGroup,
    ]
);

pub fn init(cx: &mut App) {
    let (window, sidebar) = (Some("Settings"), Some("SettingsNav"));
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-,", Toggle, Some("Workspace")),
            KeyBinding::new("escape", Dismiss, window),
            KeyBinding::new("cmd-f", Find, window),
            KeyBinding::new("tab", FocusNext, window),
            KeyBinding::new("shift-tab", FocusPrevious, window),
            KeyBinding::new("down", NextRow, sidebar),
            KeyBinding::new("up", PreviousRow, sidebar),
            KeyBinding::new("enter", OpenRow, sidebar),
            KeyBinding::new("left", FoldGroup, sidebar),
            KeyBinding::new("right", UnfoldGroup, sidebar),
            KeyBinding::new("enter", ConfirmMembership, Some("MembershipField")),
        ],
    );
    // Open Settings switch to About themselves (they have focus); otherwise the action reaches the
    // app, and the active window opens them on About.
    cx.on_action(|_: &About, cx| open_in_active_window(Section::About, cx));
    cx.on_action(|_: &ShowMemoryReport, cx| open_in_active_window(Section::Memory, cx));
}

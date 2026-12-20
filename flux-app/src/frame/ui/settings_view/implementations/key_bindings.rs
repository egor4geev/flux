use gpui::{App, KeyBinding, actions};

use crate::app::memory_settings::ShowMemoryReport;
use crate::frame::model::settings_view::Section;
use crate::frame::ui::settings_view::open_in_active_window;

actions!(settings, [Toggle, Dismiss, About]);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-,", Toggle, Some("Workspace")),
            KeyBinding::new("escape", Dismiss, Some("Settings")),
        ],
    );
    // Open Settings switch to About themselves (they have focus); otherwise the action reaches the
    // app, and the active window opens them on About.
    cx.on_action(|_: &About, cx| open_in_active_window(Section::About, cx));
    cx.on_action(|_: &ShowMemoryReport, cx| open_in_active_window(Section::Memory, cx));
}

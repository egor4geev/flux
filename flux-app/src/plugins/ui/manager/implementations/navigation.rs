use gpui::{App, Context, KeyBinding, Window, actions};

use crate::frame::settings_view::{self, Section};
use crate::workspace::Workspace;

actions!(plugin_manager, [SelectNext, SelectPrevious]);

pub fn init(cx: &mut App) {
    // ↑ / ↓ go through the list from its search field.
    let context = Some("PluginManager");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
        ],
    );
}

/// Opens Settings on Plugins: the palette's «Plugins…», a notification about a plugin.
pub fn open(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    settings_view::open(workspace, Section::Plugins, window, cx);
}

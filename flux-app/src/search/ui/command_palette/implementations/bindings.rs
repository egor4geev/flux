use gpui::{App, Context, KeyBinding, Window, actions};

use crate::base::picker::Picker;
use crate::search::ui::command_palette::CommandPalette;
use crate::workspace::Workspace;

actions!(command_palette, [Toggle]);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [KeyBinding::new("cmd-shift-p", Toggle, Some("Workspace"))],
    );
}

pub fn toggle(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let plugins = workspace.plugins.read(cx);
    let plugin_commands = plugins.palette_commands(cx);
    let plugin_windows = plugins.palette_tool_windows();
    workspace.toggle_modal(window, cx, |window, cx| {
        let palette = CommandPalette::new(plugin_commands, plugin_windows, window, cx);
        Picker::new(palette, window, cx)
    });
}

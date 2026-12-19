use std::path::Path;

use gpui::{App, Context, KeyBinding, Window, actions};

use crate::base::picker::Picker;
use crate::i18n::trf;
use crate::search::ui::file_finder::FileFinder;
use crate::workspace::Workspace;

actions!(file_finder, [Toggle]);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(cx, [KeyBinding::new("cmd-p", Toggle, Some("Workspace"))]);
}

pub fn toggle(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let Some(root) = workspace.root().map(Path::to_path_buf) else {
        workspace.show_message(
            trf(
                "No project folder — open one with {0}",
                &[&crate::base::keymap::shortcut("workspace::Open", "cmd-o")],
            )
            .into(),
            cx,
        );
        return;
    };
    let weak = cx.entity().downgrade();
    workspace.toggle_modal(window, cx, move |window, cx| {
        let finder = FileFinder::new(root, weak, cx);
        Picker::new(finder, window, cx)
    });
}

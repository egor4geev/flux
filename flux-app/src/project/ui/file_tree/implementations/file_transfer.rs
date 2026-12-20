use gpui::prelude::*;
use gpui::{Context, FileDropEvent, canvas};

use crate::project::ui::file_tree::FileTreePanel;

/// Files from Finder or Explorer dragged out of the window again end their drag without a drop or
/// a move over the panel: the drop highlight goes with them.
pub(in crate::project::ui::file_tree) fn files_drag_exit(
    cx: &mut Context<FileTreePanel>,
) -> impl IntoElement + use<> {
    let panel = cx.entity().downgrade();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            window.on_mouse_event(move |event: &FileDropEvent, _, _, cx| {
                if matches!(event, FileDropEvent::Exited) {
                    panel
                        .update(cx, |panel, cx| panel.set_drop_target(None, cx))
                        .ok();
                }
            })
        },
    )
    .absolute()
    .size_0()
}

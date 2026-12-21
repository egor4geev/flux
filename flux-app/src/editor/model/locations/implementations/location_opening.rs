//! Opening a place, or the list of several.

use gpui::{Context, Window};

use crate::base::picker::Picker;
use crate::editor::model::locations::{ListKind, LocationList, LocationRow};
use crate::editor::navigation::Place;
use crate::workspace::Workspace;

/// Shows the rows as a list; Enter jumps to the chosen place. Like JetBrains' Show Usages, the list
/// opens under the caret it is about (if the editor still has focus), otherwise at the top center.
pub(crate) fn open(
    workspace: &mut Workspace,
    kind: ListKind,
    rows: Vec<LocationRow>,
    origin: Option<Place>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let anchor = crate::workspace::Workspace::caret_point(workspace, window, cx);
    let weak = cx.entity().downgrade();
    workspace.toggle_modal(window, cx, move |window, cx| {
        Picker::new(LocationList::new(kind, rows, weak, origin), window, cx)
    });
    if let Some(anchor) = anchor {
        workspace.anchor_modal(anchor);
    }
}

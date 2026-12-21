//! The history of jumps: the current place, going back and forward.

use gpui::{App, Entity};

use crate::editor::Editor;
use crate::editor::model::navigation::Place;

/// How many places Back remembers.
pub(in crate::editor::model::navigation) const HISTORY_LIMIT: usize = 100;

/// The cursor of the document, if it has a file.
pub fn current_place(editor: &Entity<Editor>, cx: &App) -> Option<Place> {
    let document = &editor.read(cx).document;
    Some(Place {
        path: document.path()?.to_path_buf(),
        position: document.selection().primary().head,
    })
}

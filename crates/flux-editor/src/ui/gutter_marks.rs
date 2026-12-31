//! The marks of the gutter: buttons between the line numbers and the text where something can be run.
//! What they stand for is up to who sets them ([`Editor::set_gutter_marks`]); a click comes back as
//! [`EditorEvent::GutterMarkClicked`]. They follow the edits until they are set again.
//!
//! [`Editor::set_gutter_marks`]: crate::Editor::set_gutter_marks
//! [`EditorEvent::GutterMarkClicked`]: crate::api::EditorEvent::GutterMarkClicked

mod implementations {
    pub(super) mod drawing;
    pub(super) mod following;
}

pub(in crate::ui) use implementations::drawing::COLUMN;
pub(crate) use implementations::drawing::{column_width, prepaint};
pub(crate) use implementations::following::text_changed;

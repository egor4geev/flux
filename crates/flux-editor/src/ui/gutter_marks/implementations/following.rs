use flux_core::{Assoc, TextChange};
use gpui::Context;

use crate::Editor;
use crate::api::GutterMark;

impl Editor {
    /// The marks of the gutter from now on; none — a text that can't have them: it has no place for
    /// them either.
    pub fn set_gutter_marks(&mut self, marks: Option<Vec<GutterMark>>, cx: &mut Context<Self>) {
        if self.gutter_marks != marks {
            self.gutter_marks = marks;
            cx.notify();
        }
    }

    /// Whether a line can show one more thing in the marks' place.
    pub(in crate::ui) fn has_free_mark_place(&self, line: usize) -> bool {
        (self.gutter_marks())
            .is_some_and(|marks| !self.preview && marks.iter().all(|mark| mark.line != line))
    }

    /// The marks as they stand now: where the edits have moved them.
    pub fn gutter_marks(&self) -> Option<&[GutterMark]> {
        self.gutter_marks.as_deref()
    }
}

/// The text changed: each mark stays with its line until the marks are set again.
pub(crate) fn text_changed(editor: &mut Editor, changes: &[TextChange]) {
    let Some(marks) = &mut editor.gutter_marks else {
        return;
    };
    let text = editor.document.text().clone();
    for (index, change) in changes.iter().enumerate() {
        let (before, after) = (
            &change.old_text,
            changes.get(index + 1).map_or(&text, |next| &next.old_text),
        );
        for mark in &mut *marks {
            mark.line = change
                .changes
                .map_line(mark.line, before, after, Assoc::After);
        }
    }
}

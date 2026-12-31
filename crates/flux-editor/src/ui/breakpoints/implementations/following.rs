//! What is shown, set from outside, and kept on its lines while the text is edited.

use flux_core::{ChangeSet, Rope, TextChange};
use gpui::{Context, EventEmitter, SharedString};

use crate::api::{BreakpointEvent, BreakpointMark, ExecutionMark, InlineValue};
use crate::model::rename::difference;
use crate::ui::breakpoints::DebugMarks;
use crate::{Autoscroll, Editor};

/// A value is no longer than this: a line on screen has no room for more.
const LONGEST_VALUE: usize = 400;

impl EventEmitter<BreakpointEvent> for Editor {}

impl Editor {
    /// The breakpoints from now on; none — a text that can't have them: it has no place for them
    /// either.
    pub fn set_breakpoints(
        &mut self,
        breakpoints: Option<Vec<BreakpointMark>>,
        cx: &mut Context<Self>,
    ) {
        let breakpoints = breakpoints.map(|mut breakpoints| {
            breakpoints.sort_by_key(|breakpoint| breakpoint.line);
            breakpoints
        });
        if self.debug.breakpoints != breakpoints {
            self.debug.breakpoints = breakpoints;
            cx.notify();
        }
    }

    /// The breakpoints as they stand now: where the edits have moved them.
    pub fn breakpoints(&self) -> Option<&[BreakpointMark]> {
        self.debug.breakpoints.as_deref()
    }

    pub fn breakpoint_at(&self, line: usize) -> Option<&BreakpointMark> {
        let breakpoints = self.breakpoints()?;
        let index = breakpoints.binary_search_by_key(&line, |breakpoint| breakpoint.line);
        index.ok().map(|index| &breakpoints[index])
    }

    /// Where the breakpoints would stand if the text became `text`, as reading the file again makes it.
    pub fn breakpoints_in(&self, text: &str) -> Vec<BreakpointMark> {
        marks_in(self.breakpoints(), self.document.text(), text)
    }

    /// A line to be told about as about a breakpoint's ([`BreakpointEvent::Moved`]): one is to be set
    /// there.
    pub fn watch_line(&mut self, line: Option<usize>) {
        self.debug.watched = line;
    }

    /// Where the edits have moved the watched line; `None` — it is gone, or there is none.
    pub fn watched_line(&self) -> Option<usize> {
        self.debug.watched
    }

    /// The line where the program being debugged stands; `None` — it isn't in this text.
    pub fn set_execution(&mut self, execution: Option<ExecutionMark>, cx: &mut Context<Self>) {
        if self.debug.execution != execution {
            self.debug.execution = execution;
            cx.notify();
        }
    }

    pub fn execution(&self) -> Option<ExecutionMark> {
        self.debug.execution
    }

    /// Brings that line into sight, to the middle if it isn't there; the caret stays where it is.
    pub fn show_execution(&mut self, cx: &mut Context<Self>) {
        if self.debug.execution.is_some() {
            self.autoscroll = Some(Autoscroll::Execution);
            self.glide_next = true;
            cx.notify();
        }
    }

    /// What the variables of the lines hold, one for a line.
    pub fn set_inline_values(&mut self, mut values: Vec<InlineValue>, cx: &mut Context<Self>) {
        values.sort_by_key(|value| value.line);
        values.dedup_by_key(|value| value.line);
        for value in &mut values {
            value.text = in_one_line(&value.text);
        }
        if self.debug.values != values {
            self.debug.values = values;
            cx.notify();
        }
    }
}

fn marks_in(marks: Option<&[BreakpointMark]>, old: &Rope, text: &str) -> Vec<BreakpointMark> {
    let new = Rope::from_str(text);
    let mut debug = DebugMarks {
        breakpoints: marks.map(<[_]>::to_vec),
        ..DebugMarks::default()
    };
    if let Some((range, with)) = difference(old, &new) {
        let edit = (range.start, range.end, Some(with));
        let change = TextChange {
            old_text: old.clone(),
            changes: ChangeSet::from_changes(old.len_chars(), [edit]),
        };
        debug.follow(&change, &new);
    }
    debug.breakpoints.unwrap_or_default()
}

/// A value as a line can show it.
fn in_one_line(text: &SharedString) -> SharedString {
    let long = text.chars().nth(LONGEST_VALUE).is_some();
    if !long && !text.contains(char::is_control) {
        return text.clone();
    }
    let shown = text.chars().take(LONGEST_VALUE);
    let mut line: String = shown
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if long {
        line.push('…');
    }
    line.into()
}

/// The text changed: what is shown stays with its code.
pub(crate) fn text_changed(editor: &mut Editor, changes: &[TextChange], cx: &mut Context<Editor>) {
    let text = editor.document.text();
    let mut moved = false;
    for (index, change) in changes.iter().enumerate() {
        let new = changes.get(index + 1).map_or(text, |next| &next.old_text);
        moved |= editor.debug.follow(change, new);
    }
    if moved {
        cx.emit(BreakpointEvent::Moved);
    }
}

#[cfg(test)]
mod tests {
    use flux_core::{Document, EditKind, Transaction};

    use super::*;
    use crate::api::BreakpointSign;

    const TEXT: &str = "one\ntwo\nthree\nfour\nfive\n";

    /// A document with breakpoints, edited as the editor edits it.
    struct Edited {
        document: Document,
        debug: DebugMarks,
    }

    impl Edited {
        fn new(lines: &[usize]) -> Self {
            let marks = lines.iter().map(|&line| BreakpointMark {
                id: line as u64,
                line,
                sign: BreakpointSign::Plain,
                muted: false,
                tooltip: SharedString::default(),
            });
            Self {
                document: Document::from_text(TEXT),
                debug: DebugMarks {
                    breakpoints: Some(marks.collect()),
                    ..DebugMarks::default()
                },
            }
        }

        fn follow(&mut self, changes: Vec<TextChange>) {
            for (index, change) in changes.iter().enumerate() {
                let after = changes.get(index + 1).map(|next| &next.old_text);
                self.debug
                    .follow(change, after.unwrap_or(self.document.text()));
            }
        }

        /// The characters between `from` and `to` give way to `with`.
        fn edit(&mut self, from: usize, to: usize, with: &str) -> &mut Self {
            let length = self.document.text().len_chars();
            let changes = ChangeSet::from_changes(length, [(from, to, Some(with.to_string()))]);
            let change = self
                .document
                .apply(Transaction::new(changes), EditKind::Other);
            self.follow(change.into_iter().collect());
            self
        }

        fn undo(&mut self) -> &mut Self {
            let changes = self.document.undo().expect("there is an edit");
            self.follow(changes);
            self
        }

        fn redo(&mut self) -> &mut Self {
            let changes = self.document.redo().expect("there is an undone edit");
            self.follow(changes);
            self
        }

        fn at(&self) -> Vec<(u64, usize)> {
            let marks = self.debug.breakpoints.iter().flatten();
            marks.map(|mark| (mark.id, mark.line)).collect()
        }
    }

    #[test]
    fn undo_and_redo_bring_the_breakpoints_along() {
        let mut text = Edited::new(&[1, 3]);
        // ↵ at the beginning of "two", then in the middle of "four".
        assert_eq!(text.edit(4, 4, "\n").at(), [(1, 2), (3, 4)]);
        assert_eq!(text.edit(17, 17, "\n").at(), [(1, 2), (3, 4)]);
        assert_eq!(text.undo().at(), [(1, 2), (3, 4)]);
        assert_eq!(text.undo().at(), [(1, 1), (3, 3)]);
        assert_eq!(text.redo().at(), [(1, 2), (3, 4)]);
        assert_eq!(text.redo().at(), [(1, 2), (3, 4)]);
    }

    #[test]
    fn a_breakpoint_of_a_deleted_line_doesnt_come_back() {
        let mut text = Edited::new(&[1, 3]);
        assert_eq!(text.edit(4, 8, "").at(), [(3, 2)]);
        assert_eq!(text.undo().at(), [(3, 3)]);
        assert_eq!(text.redo().at(), [(3, 2)]);
    }

    #[test]
    fn joined_lines_keep_the_upper_breakpoint() {
        let mut text = Edited::new(&[1, 2]);
        assert_eq!(text.edit(7, 8, " ").at(), [(1, 1)]);
        assert_eq!(text.undo().at(), [(1, 1)]);
    }

    #[test]
    fn a_replaced_text_keeps_the_breakpoints_of_the_same_lines() {
        let mut text = Edited::new(&[1, 4]);
        let length = TEXT.chars().count();
        let new = "zero\none\ntwo\nfour\nfive\n";
        assert_eq!(text.edit(0, length, new).at(), [(1, 2), (4, 4)]);
        assert_eq!(text.undo().at(), [(1, 1), (4, 4)]);
        assert_eq!(text.edit(0, length, "").at(), []);
    }

    #[test]
    fn the_program_the_values_and_the_watched_line_go_along() {
        let mut text = Edited::new(&[1]);
        let value = |line| InlineValue {
            line,
            text: "n = 1".into(),
            changed: false,
        };
        text.debug.execution = Some(ExecutionMark { line: 2, top: true });
        text.debug.watched = Some(3);
        text.debug.values = vec![value(1), value(4)];
        // A line above, and "two" is another word.
        text.edit(0, 0, "zero\n").edit(9, 12, "2");
        assert_eq!(text.at(), [(1, 2)]);
        assert_eq!(text.debug.execution.map(|mark| mark.line), Some(3));
        assert_eq!(text.debug.watched, Some(4));
        let values = text.debug.values.iter().map(|value| value.line);
        assert_eq!(values.collect::<Vec<_>>(), [5]);
        // The watched line is deleted.
        text.edit(17, 22, "");
        assert_eq!(text.debug.watched, None);
    }

    #[test]
    fn breakpoints_go_back_to_the_text_of_the_file() {
        let mut text = Edited::new(&[1, 4]);
        text.edit(0, 0, &"more\n".repeat(20));
        assert_eq!(text.at(), [(1, 21), (4, 24)]);
        let marks = text.debug.breakpoints.as_deref();
        let back = marks_in(marks, text.document.text(), TEXT);
        let lines: Vec<usize> = back.iter().map(|mark| mark.line).collect();
        assert_eq!(lines, [1, 4]);
        assert!(marks_in(None, text.document.text(), TEXT).is_empty());
    }

    #[test]
    fn a_value_is_shown_in_one_line() {
        assert_eq!(in_one_line(&"a\nb".into()), "a b");
        let long = in_one_line(&"x".repeat(LONGEST_VALUE + 1).into());
        assert_eq!(long.chars().count(), LONGEST_VALUE + 1);
        assert!(long.ends_with('…'));
    }

    /// What an edit costs in a long text with many breakpoints.
    #[test]
    #[ignore]
    fn timing_of_many_breakpoints() {
        let source = "    let b = a + 1;\n".repeat(20_000);
        let mut text = Edited::new(&(0..300).map(|n| 13 + n * 66).collect::<Vec<_>>());
        text.document = Document::from_text(&source);
        for with in ["x", "\n"] {
            let started = std::time::Instant::now();
            for _ in 0..100 {
                text.edit(40, 40, with);
            }
            println!("100 edits with {with:?}: {:?}", started.elapsed());
        }
        assert_eq!(text.at()[0].1, 113);
        assert_eq!(text.at().len(), 300);
    }
}

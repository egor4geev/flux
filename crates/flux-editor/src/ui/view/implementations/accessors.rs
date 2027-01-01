//! Narrow public accessors for `Editor` state used by the app shell and upper domains.

use std::time::SystemTime;

use flux_core::Document;
use flux_core::text::line_start;
use gpui::{Point, SharedString, Window};

use crate::diagnostics::Diagnostics;
use crate::model::completion::detect_indent_unit;
use crate::model::named_variables::named_variables;
use crate::ui::view::{Editor, StatusInfo};
use flux_base::theme::TAB_WIDTH;

impl Editor {
    /// The underlying text document.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Mutable access to the underlying text document.
    pub fn document_mut(&mut self) -> &mut Document {
        &mut self.document
    }

    /// Diagnostics attached to this editor (language servers and plugins).
    pub fn diagnostics(&self) -> &Diagnostics {
        &self.diagnostics
    }

    /// Mutable access to diagnostics attached to this editor.
    pub fn diagnostics_mut(&mut self) -> &mut Diagnostics {
        &mut self.diagnostics
    }

    /// Whether the editor is read-only (e.g. a diff's left side or a log tab).
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Toggles read-only mode on this editor.
    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    /// Whether this editor is a multi-line message/form field rather than a regular file editor.
    pub fn is_message(&self) -> bool {
        self.message.is_some()
    }

    /// Configures this editor as a message/form field with the given placeholder text.
    pub fn set_message_placeholder(&mut self, placeholder: SharedString) {
        self.message = Some(placeholder);
    }

    /// Current pixel scroll offset.
    pub fn scroll_offset(&self) -> Point<f32> {
        self.scroll
    }

    /// Sets the pixel scroll offset directly.
    pub fn set_scroll_offset(&mut self, scroll: Point<f32>) {
        self.scroll = scroll;
    }

    /// Cancels any pending autoscroll to the caret on the next frame.
    pub fn clear_autoscroll(&mut self) {
        self.autoscroll = None;
    }

    /// Last known on-disk modification time of the open file.
    pub fn disk_mtime(&self) -> Option<SystemTime> {
        self.disk_mtime
    }

    /// Updates the last known on-disk modification time of the open file.
    pub fn set_disk_mtime(&mut self, mtime: Option<SystemTime>) {
        self.disk_mtime = mtime;
    }

    /// Whether a HEAD base text is known for this document in Git.
    pub fn is_tracked_in_git(&self) -> bool {
        self.git.base.is_some()
    }

    /// Whether the given 0-based line falls inside a Git change hunk.
    pub fn has_git_change_at_line(&self, line: u32) -> bool {
        self.git
            .hunks
            .iter()
            .any(|hunk| hunk.new.contains(&line) || (hunk.new.is_empty() && hunk.new.start == line))
    }

    /// Whether Git blame annotations are currently shown in the gutter.
    pub fn is_annotated(&self) -> bool {
        self.blame.is_on()
    }

    /// The variables named at the lines of the function `line` is in, from its head to `line`: a
    /// debugger shows there what they hold.
    pub fn named_variables(&self, line: usize) -> Vec<(usize, Vec<String>)> {
        let syntax = self.highlighter.syntax();
        syntax.map_or_else(Vec::new, |syntax| {
            named_variables(syntax, self.document.text(), line)
        })
    }

    /// Syntax tree language and node count for the memory report.
    pub fn tree_facts(&self) -> Option<(String, usize)> {
        self.highlighter.tree_facts()
    }

    /// Whether this editor currently holds keyboard focus in `window`.
    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus_handle.is_focused(window)
    }

    /// What the window's status bar shows of this document (the workspace draws it).
    pub fn status_info(&self) -> StatusInfo {
        let text = self.document.text();
        let primary = self.document.selection().primary();
        let line = text.char_to_line(primary.head);
        let column = primary.head - line_start(text, line);
        StatusInfo {
            message: self.status.clone(),
            line: line + 1,
            column: column + 1,
            cursors: self.document.selection().len(),
            language: self.highlighter.status(),
            line_ending: match self.document.line_ending() {
                "\r\n" => "CRLF",
                _ => "LF",
            },
            indent: match detect_indent_unit(text, TAB_WIDTH).as_str() {
                "\t" => None,
                spaces => Some(spaces.len()),
            },
        }
    }
}

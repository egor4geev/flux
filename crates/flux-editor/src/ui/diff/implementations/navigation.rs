//! Going around: the differences, the caret, the file itself, side by side ↔ unified.

use std::time::Instant;

use flux_core::text::line_start;
use flux_git::Hunk;
use gpui::prelude::*;
use gpui::{App, Context, Entity, Focusable, Window};

use crate::Editor;
use crate::api::{DiffViewEvent, Location};
use crate::model::diff::{Side, Spot, UnifiedLine, map_line, next_block, spot};
use crate::ui::diff::{DiffView, UnifiedByChoice, cursor_line};
use flux_base::motion;
use flux_base::theme;

impl DiffView {
    /// Its tab came forward: the keyboard and the mouse are its texts' own, also where the file is
    /// in sight in another area.
    pub fn come_forward(&mut self, cx: &mut Context<Self>) {
        self.caret = None;
        self.forward = self.model.is_none();
        if !self.forward {
            self.enter_texts(cx);
        }
    }

    fn enter_texts(&self, cx: &mut Context<Self>) {
        let host = Some(cx.entity_id());
        for editor in self.texts() {
            editor.update(cx, |editor, cx| editor.come_forward(host, cx));
        }
    }

    /// The texts of the tab in front are there: the keyboard, if it waits here, goes into them.
    pub(in crate::ui::diff) fn take_keyboard(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.enter_texts(cx);
        let waits = self.focus_handle.is_focused(window)
            || self
                .working
                .as_ref()
                .is_some_and(|editor| editor.focus_handle(cx).is_focused(window));
        if waits {
            window.focus(&self.focus_handle(cx));
        }
    }

    /// The keyboard stays with what is drawn: a note that stands instead of the texts takes it from
    /// them, and they take it back.
    pub(in crate::ui::diff) fn keep_keyboard(
        &mut self,
        note: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !note {
            if self.model.is_some() && self.focus_handle.is_focused(window) {
                self.take_keyboard(window, cx);
            }
            return;
        }
        let host = Some(cx.entity_id());
        let here = self.texts().iter().any(|editor| {
            let editor = editor.read(cx);
            editor.host == host && editor.focus_handle.is_focused(window)
        });
        if here {
            window.focus(&self.focus_handle);
        }
    }

    /// The editors in sight, the left one first.
    pub(in crate::ui::diff) fn texts(&self) -> Vec<Entity<Editor>> {
        let editors = match self.unified {
            true => [&self.unified_editor, &None],
            false => [&self.base_editor, &self.working],
        };
        editors.into_iter().flatten().cloned().collect()
    }

    /// The text whose caret counts: the one with the keyboard, else the right one.
    fn caret_text(&self, window: &Window, cx: &App) -> Option<Entity<Editor>> {
        let texts = self.texts();
        let focused = texts
            .iter()
            .find(|editor| editor.focus_handle(cx).is_focused(window));
        focused.or(texts.last()).cloned()
    }

    /// Notices that the caret moved here. While the file's own tab has the keyboard, the caret is
    /// that tab's.
    pub(in crate::ui::diff) fn see_caret(&mut self, window: &Window, cx: &Context<Self>) {
        let Some(editor) = self.caret_text(window, cx) else {
            return;
        };
        let read = editor.read(cx);
        let at = (editor.entity_id(), read.document.selection().primary().head);
        let was = self.caret.replace(at);
        if read.host == Some(cx.entity_id()) && was.is_some_and(|was| was != at) {
            self.caret_moved = true;
        }
    }

    /// Where the caret is, once it was moved here.
    pub(in crate::ui::diff) fn caret_spot(
        &self,
        hunks: &[Hunk],
        window: &Window,
        cx: &App,
    ) -> Option<Spot> {
        if !self.caret_moved {
            return None;
        }
        let editor = self.caret_text(window, cx)?;
        let line = cursor_line(&editor, cx);
        if self.unified {
            let (_, unified) = self.unified_text.as_ref()?;
            return Some(match *unified.lines.get(line)? {
                UnifiedLine::Removed { hunk, .. } | UnifiedLine::Added { hunk, .. } => {
                    Spot::Block(hunk)
                }
                UnifiedLine::Context { old, .. } => Spot::Same {
                    old,
                    next: hunks.partition_point(|hunk| hunk.old.start <= old),
                },
            });
        }
        let from_old = self.base_editor.as_ref() == Some(&editor);
        Some(spot(hunks, line as u32, from_old))
    }

    /// F7 / ⇧F7: the next / previous block after (before) the caret, or after the current one while
    /// the caret wasn't touched; past the last one, the first.
    pub(in crate::ui::diff) fn go_to_difference(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.rows.clone();
        if rows.hunks.is_empty() {
            return;
        }
        let caret = self.caret_spot(&rows.hunks, window, cx);
        self.current = next_block(caret, self.current, rows.hunks.len(), forward);
        let hunk = &rows.hunks[self.current];
        let host = Some(cx.entity_id());
        let mut go = |editor: &Option<Entity<Editor>>, line: usize| {
            let Some(editor) = editor else {
                return;
            };
            editor.update(cx, |editor, cx| {
                let position = editor.position(line, 0);
                editor.in_view(host, |editor| editor.select_range(position..position, cx));
            });
        };
        if self.unified {
            if let Some((_, unified)) = &self.unified_text {
                go(&self.unified_editor, unified.hunk_starts[self.current]);
            }
        } else {
            go(&self.base_editor, hunk.old.start as usize);
            go(&self.working, hunk.new.start as usize);
            let left = self
                .base_editor
                .as_ref()
                .is_some_and(|editor| editor.focus_handle(cx).is_focused(window));
            self.driver = if left { Side::Left } else { Side::Right };
        }
        // This move is not the user's: what the caret says stays as it was.
        self.caret = self.caret_text(window, cx).map(|editor| {
            let head = editor.read(cx).document.selection().primary().head;
            (editor.entity_id(), head)
        });
        cx.notify();
    }

    /// Whether F4 has a file to open: the working copy is on the right, or the file exists in the
    /// working tree (a comparison of revisions opens the file as it is now).
    pub(in crate::ui::diff) fn can_jump(&self) -> bool {
        if self.proposal.is_some() {
            return self.path.exists();
        }
        match &self.compare {
            None => self.working.is_some() || self.binary,
            Some(_) if self.working_copy().is_some() => true,
            Some(_) => self.path.exists(),
        }
    }

    /// F4, ⌘↓: the file in its own tab, at the cursor's line (a HEAD line — where it is in the
    /// working copy).
    pub(in crate::ui::diff) fn jump_to_source(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_jump() {
            return;
        }
        let hunks: &[Hunk] = self.model.as_ref().map_or(&[], |model| &model.hunks);
        let on_left = |editor: &Entity<Editor>| self.base_editor.as_ref() == Some(editor);
        let (line, column) = match self.caret_text(window, cx) {
            None => (0, 0),
            Some(editor) if self.unified => match &self.unified_text {
                Some((_, unified)) => {
                    let line = unified.new_line_of(cursor_line(&editor, cx), hunks);
                    (line as usize, 0)
                }
                None => (0, 0),
            },
            // A proposal: the file is the left side; a line of the proposal goes where it would be
            // in the file.
            Some(editor) if self.proposal.is_some() => {
                let line = cursor_line(&editor, cx);
                match on_left(&editor) {
                    true => (line, 0),
                    false => (map_line(hunks, line as f32, false).floor() as usize, 0),
                }
            }
            Some(editor) if on_left(&editor) => {
                let line = cursor_line(&editor, cx) as f32;
                (map_line(hunks, line, true).floor() as usize, 0)
            }
            Some(editor) => {
                let document = &editor.read(cx).document;
                let head = document.selection().primary().head;
                let line = document.text().char_to_line(head);
                (line, head - line_start(document.text(), line))
            }
        };
        cx.emit(DiffViewEvent::OpenFile(Location {
            path: self.path.clone(),
            line,
            start: column,
            end: column,
        }));
    }

    /// Switches between side by side and unified, keeping the place: the top line of one view is
    /// the top line of the other.
    pub(in crate::ui::diff) fn set_unified(
        &mut self,
        unified: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if unified == self.unified || self.brief || !self.comparable() {
            return;
        }
        self.top = self.top_line(cx);
        self.unified = unified;
        cx.set_global(UnifiedByChoice(unified));
        self.switched = motion::enabled().then(Instant::now);
        self.caret = None;
        self.caret_moved = false;
        self.synced = None;
        if unified {
            self.ensure_unified(window, cx);
        }
        window.focus(&self.focus_handle(cx));
        cx.notify();
    }

    /// The line of the right side at the top of the view.
    fn top_line(&self, cx: &mut Context<Self>) -> Option<u32> {
        let host = Some(cx.entity_id());
        let editor = self.texts().pop()?;
        let line = editor.update(cx, |editor, _| {
            editor.in_view(host, |editor| {
                let row = (editor.scroll.y / theme::line_height()).floor().max(0.);
                editor.wrap.line_at_top(row as usize)
            })
        });
        match (self.unified, &self.unified_text, &self.model) {
            (true, Some((_, text)), Some(model)) => Some(text.new_line_of(line, &model.hunks)),
            _ => Some(line as u32),
        }
    }
}

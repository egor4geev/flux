use std::ops::Range as Utf16Range;
use std::rc::Rc;
use std::time::Instant;

use flux_core::movement::{self, Direction};
use flux_core::{Document, EditKind, Range, Rope, Selection, Transaction, edit};
use gpui::prelude::*;
use gpui::{
    App, Bounds, ClipboardEntry, ClipboardItem, Context, CursorStyle, EntityInputHandler,
    EventEmitter, FocusHandle, Focusable, IntoElement, KeyContext, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, Render, ScrollWheelEvent, SharedString, UTF16Selection, Window,
    div, point, px, size,
};

use crate::api::PromptInputEvent;
use crate::model::prompt_input::field::{
    Stretches, Styling, is_only_breaks, line_start_range, normalize, text_to_send,
};
use crate::motion;
use crate::theme::{self, Theme};
use crate::ui::prompt_input::field::{
    Backspace, CONTEXT, Copy, Cut, Delete, DeleteToLineStart, DeleteWordBackward, InsertNewline,
    MoveDown, MoveLeft, MoveLineEnd, MoveLineStart, MoveRight, MoveToEnd, MoveToStart, MoveUp,
    MoveWordLeft, MoveWordRight, Paste, PromptElement, PromptInput, Redo, SelectAll, SelectDown,
    SelectLeft, SelectLineEnd, SelectLineStart, SelectRight, SelectToEnd, SelectToStart, SelectUp,
    SelectWordLeft, SelectWordRight, Undo,
};

/// The message's font size and line height (the interface font).
const TEXT_SIZE: f32 = 13.;

const LINE_HEIGHT: f32 = 20.;

/// The same of a page's text ([`PromptInput::page`]).
const PAGE_TEXT_SIZE: f32 = 14.;

const PAGE_LINE_HEIGHT: f32 = 24.;

/// The field grows up to this many rows, then scrolls.
const MAX_ROWS: usize = 10;

impl EventEmitter<PromptInputEvent> for PromptInput {}

impl PromptInput {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            document: Document::from_text(""),
            focus_handle: cx.focus_handle(),
            placeholder: placeholder.into(),
            marked_range: None,
            max_rows: MAX_ROWS,
            page: false,
            scroll_y: px(0.),
            autoscroll: false,
            goal_x: None,
            layout: None,
            selecting: false,
            menu_open: false,
            height_glide: None,
            drawn_height: px(0.),
            takes_files: false,
            styling: None,
            styled: None,
        }
    }

    /// Styles the text as it is typed (none — plain): the parent's Markdown, say. The stretches
    /// are made again (functions can't be told apart).
    pub fn set_styling(&mut self, styling: Option<Styling>, cx: &mut Context<Self>) {
        if self.styling.is_none() && styling.is_none() {
            return;
        }
        self.styling = styling;
        self.styled = None;
        cx.notify();
    }

    /// The stretches of the text as it is now: made again only when the text changed.
    fn restyle(&mut self) {
        let Some(styling) = self.styling else {
            self.styled = None;
            return;
        };
        let text = self.document.text();
        if self
            .styled
            .as_ref()
            .is_some_and(|styled| *text == styled.text.as_str())
        {
            return;
        }
        let markup = styling(&text.to_string());
        self.styled = Some(Rc::new(Stretches::new(text, markup)));
    }

    /// The styling as it is now, when it hides marks: the edits and the motions work on what is
    /// shown with it.
    fn concealed(&mut self) -> Option<Rc<Stretches>> {
        self.restyle();
        self.styled
            .clone()
            .filter(|styled| styled.concealed.hides())
    }

    /// Where the caret rests at the place of `pos` (the marks hidden as drawn last).
    fn snap(&self, pos: usize) -> usize {
        match &self.styled {
            Some(styled) if styled.concealed.hides() => styled
                .concealed
                .snap(pos)
                .min(self.document.text().len_chars()),
            _ => pos,
        }
    }

    /// An empty pair the formatting put at the caret goes when the caret leaves it with nothing
    /// typed in it.
    fn drop_blank_spans(&mut self, cx: &mut Context<Self>) {
        let Some(styled) = self.concealed() else {
            return;
        };
        let changes = styled.concealed.blank_spans(self.cursor());
        if !changes.is_empty() {
            let tx = Transaction::change(self.document.text(), changes);
            self.apply(tx, EditKind::Other, cx);
        }
    }

    /// Where the character at `index` is drawn, in the window (the frame drawn last): the parent's
    /// list for a word opens by its first character.
    pub fn bounds_of(&self, index: usize) -> Option<Bounds<Pixels>> {
        let layout = self.layout.as_ref()?;
        let caret = layout.geometry.caret(index);
        Some(Bounds::new(
            layout.origin + caret,
            size(px(1.), layout.geometry.line_height),
        ))
    }

    /// The field grows up to `rows` rows, then scrolls.
    pub fn max_rows(mut self, rows: usize) -> Self {
        self.max_rows = rows.max(1);
        self
    }

    /// The text of a page: larger letters, and the field takes all the height it is given instead
    /// of growing with the text.
    pub fn page(mut self) -> Self {
        self.page = true;
        self
    }

    /// Files copied in Finder or Explorer are pasted as files, for the parent to attach
    /// ([`PromptInputEvent::FilesPasted`]); otherwise their names (Finder) or paths (Explorer) go
    /// in as text.
    pub fn takes_files(mut self) -> Self {
        self.takes_files = true;
        self
    }

    /// The hint shown while the field is empty (no redraw of its own: the parent sets it while it
    /// renders).
    pub fn set_placeholder(&mut self, placeholder: impl Into<SharedString>) {
        self.placeholder = placeholder.into();
    }

    pub fn text(&self) -> String {
        self.document.text().to_string()
    }

    /// The text to send (FluxGram part 5): the field's text without the empty pairs the
    /// formatting keys put at the caret — ⌘B, then ↵ with nothing typed, sends no `****`.
    pub fn text_to_send(&mut self) -> String {
        let text = self.document.text().clone();
        let Some(styled) = self.concealed() else {
            return text.to_string();
        };
        text_to_send(&text, &styled)
    }

    pub fn is_empty(&self) -> bool {
        self.document.text().len_chars() == 0
    }

    /// The caret: the character index of the primary selection's head.
    pub fn cursor(&self) -> usize {
        self.document.selection().primary().head
    }

    /// No selection, only a caret.
    pub fn has_selection(&self) -> bool {
        !self.document.selection().primary().is_empty()
    }

    /// Replaces the entire text (as one edit that can be undone), caret at the end. The field's
    /// height glides to the new text (a message sent, one from the history).
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let text = normalize(text);
        let len = self.document.text().len_chars();
        self.glide_height();
        self.replace(0..len, &text, cx);
    }

    /// The next change of the text glides the field's height from the height drawn last.
    fn glide_height(&mut self) {
        self.height_glide = (motion::enabled() && self.drawn_height > px(0.))
            .then(|| (self.drawn_height, Instant::now()));
    }

    /// Replaces the characters of `range` with `text`, caret after it: a mention or a command
    /// chosen from the parent's list.
    pub fn replace(&mut self, range: std::ops::Range<usize>, text: &str, cx: &mut Context<Self>) {
        let len = self.document.text().len_chars();
        let (start, end) = (range.start.min(len), range.end.min(len));
        let text = normalize(text);
        let caret = start + text.chars().count();
        if self.document.text().slice(start..end) == text.as_str() {
            return self.set_selection(Selection::point(caret), cx);
        }
        let tx = Transaction::change(self.document.text(), [(start, end, Some(text))])
            .with_selection(Selection::point(caret));
        self.apply(tx, EditKind::Other, cx);
    }

    /// The primary selection's characters, in order; an empty range is the caret.
    pub fn selected_range(&self) -> std::ops::Range<usize> {
        let primary = self.document.selection().primary();
        primary.from()..primary.to()
    }

    /// Replaces the characters of `range` with `text` as one edit that can be undone, the
    /// characters `selected` of the new text selected after: a formatting mark put around the
    /// selection keeps it selected.
    pub fn replace_selecting(
        &mut self,
        range: std::ops::Range<usize>,
        text: &str,
        selected: std::ops::Range<usize>,
        cx: &mut Context<Self>,
    ) {
        let len = self.document.text().len_chars();
        let (start, end) = (range.start.min(len), range.end.min(len));
        let text = normalize(text);
        let new_len = len - (end - start) + text.chars().count();
        let selection = Selection::single(selected.start.min(new_len), selected.end.min(new_len));
        let tx = Transaction::change(self.document.text(), [(start, end, Some(text))])
            .with_selection(selection);
        self.apply(tx, EditKind::Other, cx);
    }

    /// Types `text` at the caret (over the selection).
    pub fn insert(&mut self, text: &str, cx: &mut Context<Self>) {
        let text = normalize(text);
        self.type_text(&text, EditKind::Other, cx);
    }

    /// Types `text` at the caret, over the selection: where the field hides marks, those the
    /// selection crosses stay balanced ([`Concealed::delete`](crate::model::prompt_input::conceal::Concealed::delete)).
    fn type_text(&mut self, text: &str, kind: EditKind, cx: &mut Context<Self>) {
        let primary = self.document.selection().primary();
        if !primary.is_empty()
            && let Some(styled) = self.concealed()
        {
            let (changes, caret) =
                styled
                    .concealed
                    .delete(primary.from(), primary.to(), text, primary.from());
            let tx = Transaction::change(self.document.text(), changes)
                .with_selection(Selection::point(caret));
            return self.apply(tx, kind, cx);
        }
        self.edit(kind, cx, |rope, sel| edit::insert_text(rope, sel, text));
    }

    /// ⌫ ⌦ ⌥⌫ where the field hides marks: the selection, or the shown character (or word) before
    /// or after the caret — never a mark alone; the marks stay balanced and a span left empty
    /// loses them. False when nothing is hidden: the core's deletion does.
    fn delete_shown(&mut self, dir: Direction, word: bool, cx: &mut Context<Self>) -> bool {
        let Some(styled) = self.concealed() else {
            return false;
        };
        let concealed = &styled.concealed;
        let primary = self.document.selection().primary();
        let (from, to, caret) = if primary.is_empty() {
            let place = concealed.place(primary.head);
            let at = Range::point(place);
            let target = if word {
                movement::move_word(&concealed.shown, at, dir, false).head
            } else {
                movement::move_horizontally(&concealed.shown, at, dir, false).head
            };
            if target == place {
                return true;
            }
            let (a, b) = (place.min(target), place.max(target));
            let from = concealed.position_of(a);
            (from, concealed.position_of(b - 1) + 1, primary.head)
        } else {
            (primary.from(), primary.to(), primary.from())
        };
        let (changes, caret) = concealed.delete(from, to, "", caret);
        let tx = Transaction::change(self.document.text(), changes)
            .with_selection(Selection::point(caret));
        self.apply(tx, EditKind::Delete, cx);
        true
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        let end = self.document.text().len_chars();
        self.set_selection(Selection::single(0, end), cx);
    }

    /// The parent opened or closed its list for the text at the caret.
    pub fn set_menu_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.menu_open != open {
            self.menu_open = open;
            cx.notify();
        }
    }

    pub(in crate::ui::prompt_input::field) fn line_height(&self) -> Pixels {
        px(if self.page {
            PAGE_LINE_HEIGHT
        } else {
            LINE_HEIGHT
        })
    }

    pub(in crate::ui::prompt_input::field) fn text_size(&self) -> Pixels {
        px(if self.page { PAGE_TEXT_SIZE } else { TEXT_SIZE })
    }

    fn set_selection(&mut self, selection: Selection, cx: &mut Context<Self>) {
        let moved = *self.document.selection() != selection;
        self.document.set_selection(selection);
        self.marked_range = None;
        self.autoscroll = true;
        if moved {
            cx.emit(PromptInputEvent::SelectionChanged);
        }
        cx.notify();
    }

    /// A motion of the core; where the field hides marks, on the shown text.
    fn motion(&mut self, cx: &mut Context<Self>, f: impl Fn(&Rope, Range) -> Range) {
        self.goal_x = None;
        let concealed = self.concealed();
        let text = self.document.text().clone();
        let selection = self
            .document
            .selection()
            .transform(|range| match &concealed {
                Some(styled) => styled.concealed.moved(*range, &f),
                None => f(&text, *range),
            });
        self.set_selection(selection, cx);
        self.drop_blank_spans(cx);
    }

    /// ↑/↓: the row above or below as drawn, keeping the x the caret had on the first press.
    fn vertical(&mut self, rows: isize, extend: bool, cx: &mut Context<Self>) {
        self.restyle();
        let Some(layout) = self.layout.as_ref() else {
            return;
        };
        let primary = self.document.selection().primary();
        // Without extending, a selection collapses to its edge first.
        let from = if extend || primary.is_empty() {
            primary.head
        } else if rows < 0 {
            primary.from()
        } else {
            primary.to()
        };
        let goal = self.goal_x.unwrap_or_else(|| layout.geometry.caret(from).x);
        let target = self.snap(layout.geometry.vertical(from, goal, rows));
        let range = if extend {
            primary.put_cursor(target, true)
        } else {
            Range::point(target)
        };
        self.set_selection(Selection::from_range(range), cx);
        self.drop_blank_spans(cx);
        self.goal_x = Some(goal);
    }

    fn apply(&mut self, tx: Transaction, kind: EditKind, cx: &mut Context<Self>) {
        let changed = self.document.apply(tx, kind).is_some();
        self.marked_range = None;
        self.goal_x = None;
        self.autoscroll = true;
        if changed {
            cx.emit(PromptInputEvent::Changed);
        }
        cx.emit(PromptInputEvent::SelectionChanged);
        cx.notify();
    }

    fn edit(
        &mut self,
        kind: EditKind,
        cx: &mut Context<Self>,
        f: impl FnOnce(&Rope, &Selection) -> Transaction,
    ) {
        let tx = f(self.document.text(), self.document.selection());
        self.apply(tx, kind, cx);
    }

    fn history_step(
        &mut self,
        cx: &mut Context<Self>,
        step: impl FnOnce(&mut Document) -> Option<Vec<flux_core::TextChange>>,
    ) {
        if let Some(changes) = step(&mut self.document) {
            self.marked_range = None;
            self.goal_x = None;
            self.autoscroll = true;
            if !changes.is_empty() {
                cx.emit(PromptInputEvent::Changed);
            }
            cx.emit(PromptInputEvent::SelectionChanged);
            cx.notify();
        }
    }

    /// The selection for the clipboard. Where the field hides marks: the shown text, and the
    /// Markdown that keeps its formatting as the item's metadata — a field with a styling pastes
    /// that back.
    fn clipboard_item(&mut self) -> Option<ClipboardItem> {
        let range = self.document.selection().primary();
        if range.is_empty() {
            return None;
        }
        let (from, to) = (range.from(), range.to());
        let Some(styled) = self.concealed() else {
            let text = self.document.text().slice(from..to).to_string();
            return Some(ClipboardItem::new_string(text));
        };
        let plain = styled.concealed.shown_text(from, to);
        let markdown = styled.concealed.markdown(self.document.text(), from, to);
        Some(if plain == markdown {
            ClipboardItem::new_string(plain)
        } else {
            let metadata = serde_json::json!({ MARKDOWN: markdown }).to_string();
            ClipboardItem::new_string_with_metadata(plain, metadata)
        })
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.clipboard_item() {
            cx.write_to_clipboard(item);
        }
    }

    fn cut(&mut self, _: &Cut, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.clipboard_item() {
            cx.write_to_clipboard(item);
            if !self.delete_shown(Direction::Backward, false, cx) {
                self.edit(EditKind::Other, cx, |rope, sel| {
                    edit::insert_text(rope, sel, "")
                });
            }
        }
    }

    /// Text goes in at the caret; a picture (a screenshot copied to the clipboard) goes to the
    /// parent, and so do files copied in Finder or Explorer where the field takes them.
    fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        if self.takes_files
            && let Some(paths) = item.paths()
        {
            return cx.emit(PromptInputEvent::FilesPasted(paths.to_vec()));
        }
        if let Some(text) = item.text() {
            // Copied from a field that hides marks: its Markdown, where this one is styled too.
            let markdown = self
                .styling
                .and_then(|_| item.metadata())
                .and_then(|metadata| serde_json::from_str::<serde_json::Value>(metadata).ok())
                .and_then(|metadata| Some(metadata.get(MARKDOWN)?.as_str()?.to_string()));
            let text = normalize(markdown.as_deref().unwrap_or(&text));
            self.glide_height();
            return self.type_text(&text, EditKind::Other, cx);
        }
        for entry in item.into_entries() {
            if let ClipboardEntry::Image(image) = entry {
                cx.emit(PromptInputEvent::ImagePasted(image));
            }
        }
    }

    /// ⌘⌫: everything from the start of the line to the caret (or the selection).
    fn delete_to_line_start(
        &mut self,
        _: &DeleteToLineStart,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.document.selection().primary();
        let text = self.document.text();
        let (from, to) = line_start_range(text, range);
        if let Some(styled) = self.concealed() {
            let (changes, caret) = styled.concealed.delete(from, to, "", from);
            let tx = Transaction::change(self.document.text(), changes)
                .with_selection(Selection::point(caret));
            return self.apply(tx, EditKind::Delete, cx);
        }
        let tx = Transaction::change(self.document.text(), [(from, to, None)])
            .with_selection(Selection::point(from));
        self.apply(tx, EditKind::Delete, cx);
    }

    // --- Mouse ---

    /// The position for a point in the window: where the caret rests at the place drawn there.
    fn position_for_mouse(&self, position: Point<Pixels>) -> usize {
        match &self.layout {
            Some(layout) => self.snap(layout.geometry.index_at(position - layout.origin)),
            None => self.document.text().len_chars(),
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.goal_x = None;
        let concealed = self.concealed();
        let pos = self.position_for_mouse(event.position);
        let text = self.document.text();
        let selection = match event.click_count {
            // The word as shown: its marks with it.
            2 => match &concealed {
                Some(styled) => {
                    let concealed = &styled.concealed;
                    let word = movement::word_range_at(&concealed.shown, concealed.place(pos));
                    Selection::single(concealed.rest(word.anchor), concealed.rest(word.head))
                }
                None => Selection::from_range(movement::word_range_at(text, pos)),
            },
            3.. => {
                // The paragraph: the whole line, its break included.
                let line = text.char_to_line(pos);
                let start = text.line_to_char(line);
                let end = if line + 1 < text.len_lines() {
                    text.line_to_char(line + 1)
                } else {
                    text.len_chars()
                };
                Selection::single(start, end)
            }
            _ if event.modifiers.shift => {
                Selection::from_range(self.document.selection().primary().put_cursor(pos, true))
            }
            _ => Selection::point(pos),
        };
        self.selecting = true;
        self.set_selection(selection, cx);
        self.drop_blank_spans(cx);
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selecting || event.pressed_button != Some(MouseButton::Left) {
            self.selecting = false;
            return;
        }
        let pos = self.position_for_mouse(event.position);
        let primary = self.document.selection().primary().put_cursor(pos, true);
        self.set_selection(Selection::from_range(primary), cx);
    }

    fn on_scroll(&mut self, event: &ScrollWheelEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(layout) = &self.layout else {
            return;
        };
        let overflow = layout.geometry.height() - layout.bounds.size.height;
        if overflow <= px(0.) {
            return;
        }
        let delta = event.delta.pixel_delta(self.line_height());
        self.scroll_y = (self.scroll_y - delta.y).clamp(px(0.), overflow);
        cx.stop_propagation();
        cx.notify();
    }

    // --- UTF-16 ↔ characters: the IME and macOS count positions in UTF-16 ---

    fn utf16_range(&self, range: &std::ops::Range<usize>) -> Utf16Range<usize> {
        let text = self.document.text();
        text.char_to_utf16_cu(range.start)..text.char_to_utf16_cu(range.end)
    }

    fn char_range(&self, range: &Utf16Range<usize>) -> std::ops::Range<usize> {
        let text = self.document.text();
        let len = text.len_utf16_cu();
        text.utf16_cu_to_char(range.start.min(len))..text.utf16_cu_to_char(range.end.min(len))
    }

    /// The range the IME replaces: an explicitly given one or the current composition.
    fn input_range(
        &self,
        range_utf16: Option<Utf16Range<usize>>,
    ) -> Option<std::ops::Range<usize>> {
        range_utf16
            .map(|r| self.char_range(&r))
            .or_else(|| self.marked_range.clone())
    }

    fn key_context(&self) -> KeyContext {
        let mut context = KeyContext::new_with_defaults();
        context.add(CONTEXT);
        if self.menu_open {
            context.add("showing_menu");
        }
        context
    }
}

/// The clipboard metadata's key for the Markdown of a copy from a field that hides marks.
const MARKDOWN: &str = "markdown";

impl EntityInputHandler for PromptInput {
    fn text_for_range(
        &mut self,
        range_utf16: Utf16Range<usize>,
        actual_range: &mut Option<Utf16Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.char_range(&range_utf16);
        actual_range.replace(self.utf16_range(&range));
        Some(self.document.text().slice(range).to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let primary = self.document.selection().primary();
        Some(UTF16Selection {
            range: self.utf16_range(&(primary.from()..primary.to())),
            reversed: primary.head < primary.anchor,
        })
    }

    fn marked_text_range(
        &self,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Utf16Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.utf16_range(range))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked_range = None;
    }

    /// Regular character input arrives here rather than through actions.
    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Utf16Range<usize>>,
        new_text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if is_only_breaks(new_text) && self.marked_range.is_none() {
            return;
        }
        let new_text = normalize(new_text);
        let tx = match self.input_range(range_utf16) {
            Some(range) => {
                let end = range.start + new_text.chars().count();
                Transaction::change(
                    self.document.text(),
                    [(range.start, range.end, Some(new_text))],
                )
                .with_selection(Selection::point(end))
            }
            None => return self.type_text(&new_text, EditKind::Insert, cx),
        };
        self.apply(tx, EditKind::Insert, cx);
    }

    /// Intermediate IME text (CJK characters, "ё" via long press).
    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Utf16Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Utf16Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let new_text = normalize(new_text);
        let primary = self.document.selection().primary();
        let range = self
            .input_range(range_utf16)
            .unwrap_or(primary.from()..primary.to());
        let len = new_text.chars().count();
        // The selection inside the IME composition comes in UTF-16, relative to its start.
        let selected = new_selected_range_utf16
            .map(|r| {
                let starts: Vec<usize> = new_text
                    .chars()
                    .scan(0, |utf16, c| {
                        let at = *utf16;
                        *utf16 += c.len_utf16();
                        Some(at)
                    })
                    .collect();
                let to_char = |u: usize| starts.partition_point(|&at| at < u);
                range.start + to_char(r.start)..range.start + to_char(r.end)
            })
            .unwrap_or(range.start + len..range.start + len);
        let tx = Transaction::change(
            self.document.text(),
            [(range.start, range.end, Some(new_text))],
        )
        .with_selection(Selection::single(selected.start, selected.end));
        self.apply(tx, EditKind::Insert, cx);
        self.marked_range = (len > 0).then(|| range.start..range.start + len);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Utf16Range<usize>,
        _element_bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.layout.as_ref()?;
        let range = self.char_range(&range_utf16);
        let start = layout.geometry.caret(range.start);
        let end = layout.geometry.caret(range.end);
        let right = if end.y == start.y {
            end.x.max(start.x + px(1.))
        } else {
            start.x + px(1.)
        };
        Some(Bounds::from_corners(
            layout.origin + start,
            layout.origin + point(right, start.y + layout.geometry.line_height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        self.layout.as_ref()?;
        let pos = self.position_for_mouse(point);
        Some(self.document.text().char_to_utf16_cu(pos))
    }
}

impl Focusable for PromptInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for PromptInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use Direction::{Backward, Forward};
        self.restyle();
        div()
            .key_context(self.key_context())
            .track_focus(&self.focus_handle)
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .when(self.page, |field| field.h_full().min_h_0())
            .text_color(Theme::ui(cx).foreground)
            .font_family(theme::ui_font())
            .text_size(self.text_size())
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(|this, _: &MoveLeft, _, cx| {
                this.motion(cx, |t, r| {
                    movement::move_horizontally(t, r, Backward, false)
                })
            }))
            .on_action(cx.listener(|this, _: &MoveRight, _, cx| {
                this.motion(cx, |t, r| movement::move_horizontally(t, r, Forward, false))
            }))
            .on_action(cx.listener(|this, _: &SelectLeft, _, cx| {
                this.motion(cx, |t, r| movement::move_horizontally(t, r, Backward, true))
            }))
            .on_action(cx.listener(|this, _: &SelectRight, _, cx| {
                this.motion(cx, |t, r| movement::move_horizontally(t, r, Forward, true))
            }))
            .on_action(cx.listener(|this, _: &MoveWordLeft, _, cx| {
                this.motion(cx, |t, r| movement::move_word(t, r, Backward, false))
            }))
            .on_action(cx.listener(|this, _: &MoveWordRight, _, cx| {
                this.motion(cx, |t, r| movement::move_word(t, r, Forward, false))
            }))
            .on_action(cx.listener(|this, _: &SelectWordLeft, _, cx| {
                this.motion(cx, |t, r| movement::move_word(t, r, Backward, true))
            }))
            .on_action(cx.listener(|this, _: &SelectWordRight, _, cx| {
                this.motion(cx, |t, r| movement::move_word(t, r, Forward, true))
            }))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| {
                if this.is_empty() {
                    cx.emit(PromptInputEvent::UpWhenEmpty);
                    return;
                }
                this.vertical(-1, false, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.vertical(1, false, cx)))
            .on_action(cx.listener(|this, _: &SelectUp, _, cx| this.vertical(-1, true, cx)))
            .on_action(cx.listener(|this, _: &SelectDown, _, cx| this.vertical(1, true, cx)))
            .on_action(cx.listener(|this, _: &MoveLineStart, _, cx| {
                this.motion(cx, |t, r| movement::move_line_start(t, r, false))
            }))
            .on_action(cx.listener(|this, _: &MoveLineEnd, _, cx| {
                this.motion(cx, |t, r| movement::move_line_end(t, r, false))
            }))
            .on_action(cx.listener(|this, _: &SelectLineStart, _, cx| {
                this.motion(cx, |t, r| movement::move_line_start(t, r, true))
            }))
            .on_action(cx.listener(|this, _: &SelectLineEnd, _, cx| {
                this.motion(cx, |t, r| movement::move_line_end(t, r, true))
            }))
            .on_action(cx.listener(|this, _: &MoveToStart, _, cx| {
                this.motion(cx, |_, r| movement::move_document_start(r, false))
            }))
            .on_action(cx.listener(|this, _: &MoveToEnd, _, cx| {
                this.motion(cx, |t, r| movement::move_document_end(t, r, false))
            }))
            .on_action(cx.listener(|this, _: &SelectToStart, _, cx| {
                this.motion(cx, |_, r| movement::move_document_start(r, true))
            }))
            .on_action(cx.listener(|this, _: &SelectToEnd, _, cx| {
                this.motion(cx, |t, r| movement::move_document_end(t, r, true))
            }))
            .on_action(cx.listener(|this, _: &Backspace, _, cx| {
                if this.cursor() == 0 && !this.has_selection() {
                    cx.emit(PromptInputEvent::BackspaceAtStart);
                    return;
                }
                if !this.delete_shown(Backward, false, cx) {
                    this.edit(EditKind::Delete, cx, edit::delete_backward)
                }
            }))
            .on_action(cx.listener(|this, _: &Delete, _, cx| {
                if !this.delete_shown(Forward, false, cx) {
                    this.edit(EditKind::Delete, cx, edit::delete_forward)
                }
            }))
            .on_action(cx.listener(|this, _: &DeleteWordBackward, _, cx| {
                if !this.delete_shown(Backward, true, cx) {
                    this.edit(EditKind::Other, cx, edit::delete_word_backward)
                }
            }))
            .on_action(cx.listener(Self::delete_to_line_start))
            .on_action(cx.listener(|this, _: &InsertNewline, _, cx| {
                this.type_text("\n", EditKind::Insert, cx)
            }))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| this.select_all(cx)))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(|this, _: &Undo, _, cx| this.history_step(cx, Document::undo)))
            .on_action(cx.listener(|this, _: &Redo, _, cx| this.history_step(cx, Document::redo)))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.selecting = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.selecting = false),
            )
            .on_scroll_wheel(cx.listener(Self::on_scroll))
            .child(PromptElement { input: cx.entity() })
    }
}

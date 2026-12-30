use std::ops::Range as Utf16Range;

use flux_core::movement::{self, Direction};
use flux_core::{Document, EditKind, Range, Rope, Selection, Transaction, edit};
use gpui::prelude::*;
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, EntityInputHandler, EventEmitter,
    FocusHandle, Focusable, Font, FontWeight, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, Render, SharedString, UTF16Selection, Window, div, point, px,
};

use crate::api::InputEvent;
use crate::components as ui;
use crate::icons::{IconName, icon};
use crate::motion::{self, TransitionExt};
use crate::theme::{self, Theme};
use crate::ui::input::{
    Backspace, Copy, Cut, Delete, DeleteToLineStart, DeleteWordBackward, InputElement, MoveLeft,
    MoveLineEnd, MoveLineStart, MoveRight, MoveWordLeft, MoveWordRight, Paste, Redo, SelectAll,
    SelectLeft, SelectLineEnd, SelectLineStart, SelectRight, SelectWordLeft, SelectWordRight,
    TextInput, Undo, is_only_breaks, single_line,
};

/// Font size and line height of the field; the large field is the query in a popover header.
const INPUT_TEXT_SIZE: f32 = 13.;

/// The corners of the compact field: a list row leaves it less room.
const COMPACT_RADIUS: f32 = 6.;

const INPUT_LINE_HEIGHT: f32 = 20.;

const LARGE_LINE_HEIGHT: f32 = 22.;

/// A page's title ([`TextInput::title`]).
const TITLE_TEXT_SIZE: f32 = 22.;

const TITLE_LINE_HEIGHT: f32 = 30.;

/// Height of a field with a border; for the compact one, it fits a list row (the name field in the
/// tree).
const FIELD_HEIGHT: f32 = 30.;

const COMPACT_HEIGHT: f32 = 22.;

const DIALOG_HEIGHT: f32 = 34.;

const ICON_SIZE: f32 = 14.;

impl EventEmitter<InputEvent> for TextInput {}

impl TextInput {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            document: Document::from_text(""),
            focus_handle: cx.focus_handle(),
            placeholder: placeholder.into(),
            marked_range: None,
            scroll_x: px(0.),
            layout: None,
            selecting: false,
            compact: false,
            code: false,
            icon: None,
            borderless: false,
            large: false,
            title: false,
            tall: false,
            masked: false,
            locked: false,
        }
    }

    /// While the text is being sent the person can't change it; the field keeps the focus, so that
    /// the window's keys work on. [`Self::set_text`] is not for the person and still works.
    pub fn set_locked(&mut self, locked: bool, cx: &mut Context<Self>) {
        if self.locked != locked {
            self.locked = locked;
            self.marked_range = None;
            cx.notify();
        }
    }

    pub(in crate::ui::input) fn text_color(&self, ui: theme::UiColors) -> gpui::Hsla {
        if self.locked {
            ui.text_muted
        } else {
            ui.foreground
        }
    }

    /// The field of a dialog ([`Sheet`](crate::sheet::Sheet)): a little taller, and Tab stops at it.
    pub fn in_dialog(mut self) -> Self {
        self.focus_handle = self.focus_handle.tab_index(0).tab_stop(true);
        self.tall = true;
        self
    }

    /// A password or a token: dots instead of the characters, no Copy or Cut.
    pub fn masked(mut self) -> Self {
        self.masked = true;
        self
    }

    /// What the empty field says now: a secret's dots once one is saved.
    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    /// No background or border: the field sits in a popover header.
    pub fn borderless(mut self) -> Self {
        self.borderless = true;
        self
    }

    /// Large font size: the main query of a popover.
    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }

    /// The title of a page, edited in its place: large semibold letters without a frame.
    pub fn title(mut self) -> Self {
        self.title = true;
        self.borderless = true;
        self
    }

    pub(in crate::ui::input) fn text_size(&self) -> Pixels {
        px(match (self.title, self.large) {
            (true, _) => TITLE_TEXT_SIZE,
            (false, true) => theme::TEXT_LG,
            (false, false) => INPUT_TEXT_SIZE,
        })
    }

    fn field_height(&self) -> Pixels {
        px(if self.tall {
            DIALOG_HEIGHT
        } else {
            FIELD_HEIGHT
        })
    }

    pub(in crate::ui::input) fn line_height(&self) -> Pixels {
        px(match (self.title, self.large) {
            (true, _) => TITLE_LINE_HEIGHT,
            (false, true) => LARGE_LINE_HEIGHT,
            (false, false) => INPUT_LINE_HEIGHT,
        })
    }

    /// The field text uses the code font (text search queries, regex).
    pub fn code(mut self) -> Self {
        self.code = true;
        self
    }

    /// Icon to the left of the text.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    fn font_family(&self) -> &'static str {
        if self.code {
            theme::code_font()
        } else {
            theme::ui_font()
        }
    }

    /// The font its text is drawn in.
    pub(in crate::ui::input) fn font(&self) -> Font {
        Font {
            weight: match self.title {
                true => FontWeight::SEMIBOLD,
                false => FontWeight::default(),
            },
            ..gpui::font(self.font_family())
        }
    }

    /// A field the height of a list row (editing a name in the file tree).
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    pub fn text(&self) -> String {
        self.document.text().to_string()
    }

    pub fn is_empty(&self) -> bool {
        self.document.text().len_chars() == 0
    }

    /// Replaces the entire text (as a single edit that can be undone), cursor to the end. `Changed`
    /// is emitted only if the text became different.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let text = single_line(text);
        if *self.document.text() == text.as_str() {
            let end = self.document.text().len_chars();
            return self.set_selection(Selection::point(end), cx);
        }
        let rope = self.document.text();
        let end = text.chars().count();
        let tx = Transaction::change(rope, [(0, rope.len_chars(), Some(text))])
            .with_selection(Selection::point(end));
        self.change(tx, EditKind::Other, cx);
    }

    /// The text a new field opens with, cursor to the end: nothing to undo, and nobody's edit.
    pub fn begin_with(&mut self, text: &str, cx: &mut Context<Self>) {
        self.document = Document::from_text(&single_line(text));
        let end = self.document.text().len_chars();
        self.set_selection(Selection::point(end), cx);
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        let end = self.document.text().len_chars();
        self.set_selection(Selection::single(0, end), cx);
    }

    /// Selects the characters of `range` (cursor at the end): the file name without the extension.
    pub fn select_range(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) {
        let len = self.document.text().len_chars();
        self.set_selection(
            Selection::single(range.start.min(len), range.end.min(len)),
            cx,
        );
    }

    fn set_selection(&mut self, selection: Selection, cx: &mut Context<Self>) {
        self.document.set_selection(selection);
        self.marked_range = None;
        cx.notify();
    }

    fn motion(&mut self, cx: &mut Context<Self>, f: impl Fn(&Rope, Range) -> Range) {
        let text = self.document.text().clone();
        let selection = self
            .document
            .selection()
            .transform(|range| f(&text, *range));
        self.set_selection(selection, cx);
    }

    /// What the person does to the text.
    fn apply(&mut self, tx: Transaction, kind: EditKind, cx: &mut Context<Self>) {
        if !self.locked {
            self.change(tx, kind, cx);
        }
    }

    fn change(&mut self, tx: Transaction, kind: EditKind, cx: &mut Context<Self>) {
        let changed = self.document.apply(tx, kind).is_some();
        self.marked_range = None;
        if changed {
            cx.emit(InputEvent::Changed);
        }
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
        if self.locked {
            return;
        }
        if let Some(changes) = step(&mut self.document) {
            self.marked_range = None;
            if !changes.is_empty() {
                cx.emit(InputEvent::Changed);
            }
            cx.notify();
        }
    }

    fn selected_text(&self) -> Option<String> {
        let range = self.document.selection().primary();
        (!range.is_empty()).then(|| {
            self.document
                .text()
                .slice(range.from()..range.to())
                .to_string()
        })
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if self.masked {
            return;
        }
        if let Some(text) = self.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn cut(&mut self, _: &Cut, _: &mut Window, cx: &mut Context<Self>) {
        if self.masked {
            return;
        }
        if let Some(text) = self.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            self.edit(EditKind::Other, cx, |rope, sel| {
                edit::insert_text(rope, sel, "")
            });
        }
    }

    fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        let text = single_line(&text);
        self.edit(EditKind::Other, cx, |rope, sel| {
            edit::insert_text(rope, sel, &text)
        });
    }

    /// Cmd+Backspace: everything from the start of the line to the cursor (or the selection).
    fn delete_to_line_start(
        &mut self,
        _: &DeleteToLineStart,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.document.selection().primary();
        let from = if range.is_empty() { 0 } else { range.from() };
        let tx = Transaction::change(self.document.text(), [(from, range.to(), None)])
            .with_selection(Selection::point(from));
        self.apply(tx, EditKind::Other, cx);
    }

    // --- Mouse ---

    fn position_for_mouse(&self, position: Point<Pixels>) -> usize {
        let len = self.document.text().len_chars();
        match &self.layout {
            Some(layout) => layout
                .line
                .column_for_x(position.x - layout.origin.x)
                .min(len),
            None => len,
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        let pos = self.position_for_mouse(event.position);
        let text = self.document.text();
        let selection = match event.click_count {
            2 => Selection::from_range(movement::word_range_at(text, pos)),
            3.. => Selection::single(0, text.len_chars()),
            _ if event.modifiers.shift => {
                Selection::from_range(self.document.selection().primary().put_cursor(pos, true))
            }
            _ => Selection::point(pos),
        };
        self.selecting = true;
        self.set_selection(selection, cx);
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

    // --- UTF-16 ↔ characters: IME and macOS count positions in UTF-16 ---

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
}

impl EntityInputHandler for TextInput {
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
        let new_text = single_line(new_text);
        let tx = match self.input_range(range_utf16) {
            Some(range) => {
                let end = range.start + new_text.chars().count();
                Transaction::change(
                    self.document.text(),
                    [(range.start, range.end, Some(new_text))],
                )
                .with_selection(Selection::point(end))
            }
            None => edit::insert_text(self.document.text(), self.document.selection(), &new_text),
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
        if self.locked {
            return;
        }
        let new_text = single_line(new_text);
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
        let start = layout.origin.x + layout.line.x_for_column(range.start);
        let end = layout.origin.x + layout.line.x_for_column(range.end);
        Some(Bounds::from_corners(
            point(start, layout.bounds.top()),
            point(end.max(start + px(1.)), layout.bounds.bottom()),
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

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use Direction::{Backward, Forward};
        let ui = Theme::ui(cx);
        let focused = self.focus_handle.is_focused(window);
        // The id lets the hover fade; the field is its own view, so a constant is unique.
        let field = div()
            .id("text-input")
            .key_context("TextInput")
            .track_focus(&self.focus_handle)
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .text_color(ui.foreground)
            .font_family(self.font_family())
            .text_size(self.text_size())
            .cursor(CursorStyle::IBeam);
        // The compact field sits in a list row: a focus ring would spill onto the neighboring rows,
        // so it has only an accent border.
        let field = match (self.borderless, self.compact) {
            (true, _) => field,
            (false, true) => field
                .h(px(COMPACT_HEIGHT))
                .px_1p5()
                .rounded(px(COMPACT_RADIUS))
                .bg(ui.input_background)
                .border_1(),
            (false, false) => field
                .h(self.field_height())
                .px_2p5()
                .rounded(px(ui::RADIUS_SM))
                .bg(ui.input_background)
                .border_1()
                .when(!focused, |field| {
                    field.hover(move |style| style.border_color(ui.text_disabled))
                }),
        };
        let icon_color = if focused { ui.text_muted } else { ui.dim };
        let field = field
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
            .on_action(cx.listener(|this, _: &Backspace, _, cx| {
                this.edit(EditKind::Delete, cx, edit::delete_backward)
            }))
            .on_action(cx.listener(|this, _: &Delete, _, cx| {
                this.edit(EditKind::Delete, cx, edit::delete_forward)
            }))
            .on_action(cx.listener(|this, _: &DeleteWordBackward, _, cx| {
                this.edit(EditKind::Other, cx, edit::delete_word_backward)
            }))
            .on_action(cx.listener(Self::delete_to_line_start))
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
            .children(
                self.icon
                    .map(|name| icon(name, icon_color).size(px(ICON_SIZE))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(InputElement { input: cx.entity() }),
            );
        // Focused, the border turns accent and the ring comes in around a full field, as macOS
        // draws it; blurred, both fade (`ui::focus_field`). A borderless field has neither.
        let focus = if self.borderless { None } else { Some(focused) };
        let ring = !self.compact;
        let (target, curve) = match focus {
            Some(true) => (1., motion::POP),
            _ => (0., motion::FADE),
        };
        field.with_transition("focus", target, curve, move |field, t| {
            let Some(focused) = focus else {
                return field;
            };
            let field = field.border_color(motion::mix(ui.input_border, ui.focus_border, t));
            if ring && t > 0. {
                field.shadow(ui::focus_ring_at(ui, t, focused))
            } else {
                field
            }
        })
    }
}

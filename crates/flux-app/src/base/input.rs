//! A single-line input field: the query in the command palette, in file search, and in the find and
//! replace bar.
//!
//! Text, selection, and undo come from `flux_core::Document`; movements and edits are core
//! functions, as in the editor: graphemes, words, and smart Home work the same way. The field
//! doesn't handle Enter, Esc, ↑/↓, and Tab; they bubble up to the parent (the picker list, the find
//! bar).

use std::ops::Range as Utf16Range;

use flux_core::movement::{self, Direction};
use flux_core::{Document, EditKind, Range, Rope, Selection, Transaction, edit};
use gpui::{
    App, Bounds, ClipboardItem, ContentMask, Context, CursorStyle, Element, ElementId,
    ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    GlobalElementId, InspectorElementId, IntoElement, KeyBinding, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, PaintQuad, Pixels, Point, Render, ShapedLine, SharedString,
    Style, TextRun, UTF16Selection, UnderlineStyle, Window, actions, div, fill, font, point,
    prelude::*, px, relative, size,
};

use crate::base::display::display_line;
use crate::base::icons::{IconName, icon};
use crate::base::motion::{self, TransitionExt};
use crate::base::theme::{self, Theme};
use crate::base::ui;
use crate::editor::element::LineLayout;

/// Font size and line height of the field; the large field is the query in a popover header.
const INPUT_TEXT_SIZE: f32 = 13.;
const INPUT_LINE_HEIGHT: f32 = 20.;
const LARGE_LINE_HEIGHT: f32 = 22.;
/// Height of a field with a border; for the compact one, it fits a list row (the name field in the
/// tree).
const FIELD_HEIGHT: f32 = 30.;
const COMPACT_HEIGHT: f32 = 22.;
const ICON_SIZE: f32 = 14.;
const CURSOR_WIDTH: f32 = 2.;

actions!(
    input,
    [
        MoveLeft,
        MoveRight,
        SelectLeft,
        SelectRight,
        MoveWordLeft,
        MoveWordRight,
        SelectWordLeft,
        SelectWordRight,
        MoveLineStart,
        MoveLineEnd,
        SelectLineStart,
        SelectLineEnd,
        Backspace,
        Delete,
        DeleteWordBackward,
        DeleteToLineStart,
        SelectAll,
        Copy,
        Cut,
        Paste,
        Undo,
        Redo,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("TextInput");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("left", MoveLeft, context),
            KeyBinding::new("right", MoveRight, context),
            KeyBinding::new("shift-left", SelectLeft, context),
            KeyBinding::new("shift-right", SelectRight, context),
            KeyBinding::new("alt-left", MoveWordLeft, context),
            KeyBinding::new("alt-right", MoveWordRight, context),
            KeyBinding::new("alt-shift-left", SelectWordLeft, context),
            KeyBinding::new("alt-shift-right", SelectWordRight, context),
            KeyBinding::new("cmd-left", MoveLineStart, context),
            KeyBinding::new("cmd-right", MoveLineEnd, context),
            KeyBinding::new("home", MoveLineStart, context),
            KeyBinding::new("end", MoveLineEnd, context),
            KeyBinding::new("cmd-shift-left", SelectLineStart, context),
            KeyBinding::new("cmd-shift-right", SelectLineEnd, context),
            KeyBinding::new("shift-home", SelectLineStart, context),
            KeyBinding::new("shift-end", SelectLineEnd, context),
            KeyBinding::new("backspace", Backspace, context),
            KeyBinding::new("shift-backspace", Backspace, context),
            KeyBinding::new("delete", Delete, context),
            KeyBinding::new("alt-backspace", DeleteWordBackward, context),
            KeyBinding::new("cmd-backspace", DeleteToLineStart, context),
            KeyBinding::new("cmd-a", SelectAll, context),
            KeyBinding::new("cmd-c", Copy, context),
            KeyBinding::new("cmd-x", Cut, context),
            KeyBinding::new("cmd-v", Paste, context),
            KeyBinding::new("cmd-z", Undo, context),
            KeyBinding::new("cmd-shift-z", Redo, context),
        ],
    );
}

/// Field events, for the parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    /// The text changed: typing, paste, deletion, undo/redo, `set_text`.
    Changed,
}

pub struct TextInput {
    document: Document,
    focus_handle: FocusHandle,
    placeholder: SharedString,
    /// Text currently being typed through the IME (not yet committed).
    marked_range: Option<std::ops::Range<usize>>,
    /// Horizontal text offset: the cursor always stays within the field.
    scroll_x: Pixels,
    /// The previous frame's layout: the mouse and IME use it to convert pixels to positions.
    layout: Option<InputLayout>,
    selecting: bool,
    /// No inner padding: the height is a text line plus the border (a field inside a list row).
    compact: bool,
    /// The code font instead of the interface font: text search queries.
    code: bool,
    /// Icon to the left of the text (a magnifier on search fields).
    icon: Option<IconName>,
    /// No background or border: the field is embedded in a popover header; the border belongs to
    /// the window.
    borderless: bool,
    /// Large font size: the query in the header of the palette, file search, and go to line.
    large: bool,
    /// A password or a token (a plugin's secret setting): dots instead of the characters, and the
    /// text can't be copied or cut.
    masked: bool,
}

/// What a masked field shows for each character.
const MASK: char = '•';

struct InputLayout {
    line: LineLayout,
    /// Screen point of the start of the text (accounting for the offset).
    origin: Point<Pixels>,
    bounds: Bounds<Pixels>,
}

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
            masked: false,
        }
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

    fn text_size(&self) -> Pixels {
        px(if self.large {
            theme::TEXT_LG
        } else {
            INPUT_TEXT_SIZE
        })
    }

    fn line_height(&self) -> Pixels {
        px(if self.large {
            LARGE_LINE_HEIGHT
        } else {
            INPUT_LINE_HEIGHT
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
            theme::UI_FONT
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
        self.apply(tx, EditKind::Other, cx);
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

    fn apply(&mut self, tx: Transaction, kind: EditKind, cx: &mut Context<Self>) {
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

/// Text for a single-line field: line breaks and tabs become spaces.
pub fn single_line(text: &str) -> String {
    text.replace("\r\n", " ").replace(['\n', '\r', '\t'], " ")
}

/// An Enter or Tab press that nobody higher up intercepted arrives in the field as text; we don't
/// insert it.
fn is_only_breaks(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| matches!(c, '\n' | '\r' | '\t'))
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
                .rounded(px(ui::RADIUS_SM))
                .bg(ui.input_background)
                .border_1(),
            (false, false) => field
                .h(px(FIELD_HEIGHT))
                .px_2p5()
                .rounded(px(ui::RADIUS_MD))
                .bg(ui.input_background)
                .border_1()
                .when(!focused, |field| {
                    field.hover(move |style| style.border_color(ui.elevated_border))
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

/// The field's line: text (or placeholder), selection, cursor.
struct InputElement {
    input: Entity<TextInput>,
}

struct InputPrepaint {
    line: LineLayout,
    /// Placeholder instead of empty text.
    placeholder: Option<ShapedLine>,
    origin: Point<Pixels>,
    selection: Option<PaintQuad>,
    cursor: Option<PaintQuad>,
}

impl IntoElement for InputElement {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for InputElement {
    type RequestLayoutState = ();
    type PrepaintState = InputPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = self.input.read(cx).line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> InputPrepaint {
        let ui = Theme::ui(cx);
        let input = self.input.read(cx);
        let text = input.document.text().clone();
        let primary = input.document.selection().primary();
        let marked = input.marked_range.clone();
        let focused = input.focus_handle.is_focused(window);
        let placeholder_text = input.placeholder.clone();
        let masked = input.masked;
        let family = input.font_family();
        let font_size = input.text_size();
        let mut scroll_x = input.scroll_x;

        let run = |len: usize, color| TextRun {
            len,
            font: font(family),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let (display, char_to_byte) = if masked {
            masked_line(text.len_chars())
        } else {
            display_line(&text, 0)
        };
        // The IME composition is underlined.
        let runs = match &marked {
            Some(marked) if !display.is_empty() => {
                let start = char_to_byte[marked.start.min(char_to_byte.len() - 1)];
                let end = char_to_byte[marked.end.min(char_to_byte.len() - 1)];
                let mut underlined = run(end - start, ui.foreground);
                underlined.underline = Some(UnderlineStyle {
                    thickness: px(1.),
                    color: Some(ui.foreground),
                    wavy: false,
                });
                [
                    run(start, ui.foreground),
                    underlined,
                    run(display.len() - end, ui.foreground),
                ]
                .into_iter()
                .filter(|run| run.len > 0)
                .collect()
            }
            _ => vec![run(display.len(), ui.foreground)],
        };
        let text_system = window.text_system().clone();
        let shaped = text_system.shape_line(display.into(), font_size, &runs, None);
        let line = LineLayout {
            shaped,
            char_to_byte,
        };
        let placeholder = (text.len_chars() == 0 && !placeholder_text.is_empty()).then(|| {
            let runs = [run(placeholder_text.len(), ui.dim)];
            text_system.shape_line(placeholder_text, font_size, &runs, None)
        });

        // Offset: the cursor stays within the field, with no empty space on the right when the text
        // gets shorter.
        let width = bounds.size.width;
        let cursor_width = px(CURSOR_WIDTH);
        let cursor_x = line.x_for_column(primary.head);
        if cursor_x - scroll_x > width - cursor_width {
            scroll_x = cursor_x - width + cursor_width;
        }
        if cursor_x < scroll_x {
            scroll_x = cursor_x;
        }
        let max_scroll = (line.shaped.width + cursor_width - width).max(px(0.));
        scroll_x = scroll_x.clamp(px(0.), max_scroll);
        let origin = point(bounds.left() - scroll_x, bounds.top());

        let selection = (!primary.is_empty()).then(|| {
            fill(
                Bounds::from_corners(
                    point(origin.x + line.x_for_column(primary.from()), bounds.top()),
                    point(origin.x + line.x_for_column(primary.to()), bounds.bottom()),
                ),
                ui.selection,
            )
        });
        let cursor = focused.then(|| {
            fill(
                Bounds::new(
                    point(origin.x + cursor_x, bounds.top()),
                    size(cursor_width, bounds.size.height),
                ),
                ui.cursor,
            )
        });

        self.input.update(cx, |input, _| input.scroll_x = scroll_x);
        InputPrepaint {
            line,
            placeholder,
            origin,
            selection,
            cursor,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        state: &mut InputPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        let line_height = bounds.size.height;
        let origin = state.origin;
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(selection) = state.selection.take() {
                window.paint_quad(selection);
            }
            match &state.placeholder {
                Some(placeholder) => placeholder.paint(bounds.origin, line_height, window, cx),
                None => state.line.shaped.paint(origin, line_height, window, cx),
            }
            .ok();
            if let Some(cursor) = state.cursor.take() {
                window.paint_quad(cursor);
            }
        });

        let line = std::mem::replace(
            &mut state.line,
            LineLayout {
                shaped: ShapedLine::default(),
                char_to_byte: vec![0],
            },
        );
        self.input.update(cx, |input, _| {
            input.layout = Some(InputLayout {
                line,
                origin,
                bounds,
            })
        });
    }
}

/// The line of a masked field of `chars` characters: a dot each, and the byte offsets of the dots
/// (as [`display_line`] gives them).
fn masked_line(chars: usize) -> (String, Vec<usize>) {
    let display: String = std::iter::repeat_n(MASK, chars).collect();
    let char_to_byte = (0..=chars).map(|column| column * MASK.len_utf8()).collect();
    (display, char_to_byte)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_masked_line_is_a_dot_per_character() {
        assert_eq!(masked_line(0), (String::new(), vec![0]));
        assert_eq!(masked_line(3), ("•••".to_string(), vec![0, 3, 6, 9]));
    }

    #[test]
    fn single_line_turns_breaks_and_tabs_into_spaces() {
        assert_eq!(single_line("a\r\nb\nc\rd\te"), "a b c d e");
        assert_eq!(single_line("привет"), "привет");
        assert_eq!(single_line(""), "");
    }

    #[test]
    fn lone_enter_or_tab_is_not_text() {
        assert!(is_only_breaks("\n"));
        assert!(is_only_breaks("\r\n"));
        assert!(is_only_breaks("\t"));
        assert!(!is_only_breaks(""));
        assert!(!is_only_breaks("a\n"));
        assert!(!is_only_breaks(" "));
    }
}

//! The editor view: connects a document from the core with the window, keyboard, mouse, and IME.

use std::ops::Range as Utf16Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use flux_core::movement::{self, Direction};
use flux_core::text::{CharClass, char_class, line_len, line_start};
use flux_core::{
    Assoc, ChangeSet, Document, EditKind, Range, Rope, Selection, TextChange, Transaction, edit,
};
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, EntityInputHandler, EventEmitter,
    FocusHandle, Focusable, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point,
    Render, ScrollWheelEvent, SharedString, Subscription, Task, UTF16Selection, Window, actions,
    div, point, prelude::*, px,
};

use crate::base::settings::{self, MarkdownLayout};
use crate::base::theme::{self, Theme};
use crate::editor::element::{EditorElement, LayoutCache};
use crate::editor::highlighter::{self, Highlighter, ParseMode};
use crate::editor::wrap::ToggleSoftWrap;
use crate::i18n::{tr, trf};
use crate::{base::motion, frame::editor_menu};

actions!(
    editor,
    [
        MoveLeft,
        MoveRight,
        MoveUp,
        MoveDown,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        MoveWordLeft,
        MoveWordRight,
        SelectWordLeft,
        SelectWordRight,
        MoveLineStart,
        MoveLineEnd,
        SelectLineStart,
        SelectLineEnd,
        MoveDocumentStart,
        MoveDocumentEnd,
        SelectDocumentStart,
        SelectDocumentEnd,
        PageUp,
        PageDown,
        AddCursorAbove,
        AddCursorBelow,
        Cancel,
        SelectAll,
        Backspace,
        Delete,
        DeleteWordBackward,
        DeleteLine,
        Newline,
        Tab,
        Undo,
        Redo,
        Copy,
        Cut,
        Paste,
        Save,
    ]
);

pub fn bind_keys(cx: &mut App) {
    let context = Some("Editor");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("left", MoveLeft, context),
            KeyBinding::new("right", MoveRight, context),
            KeyBinding::new("up", MoveUp, context),
            KeyBinding::new("down", MoveDown, context),
            KeyBinding::new("shift-left", SelectLeft, context),
            KeyBinding::new("shift-right", SelectRight, context),
            KeyBinding::new("shift-up", SelectUp, context),
            KeyBinding::new("shift-down", SelectDown, context),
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
            KeyBinding::new("cmd-up", MoveDocumentStart, context),
            KeyBinding::new("cmd-down", MoveDocumentEnd, context),
            KeyBinding::new("cmd-shift-up", SelectDocumentStart, context),
            KeyBinding::new("cmd-shift-down", SelectDocumentEnd, context),
            KeyBinding::new("pageup", PageUp, context),
            KeyBinding::new("pagedown", PageDown, context),
            KeyBinding::new("cmd-alt-up", AddCursorAbove, context),
            KeyBinding::new("cmd-alt-down", AddCursorBelow, context),
            KeyBinding::new("escape", Cancel, context),
            KeyBinding::new("cmd-a", SelectAll, context),
            KeyBinding::new("backspace", Backspace, context),
            KeyBinding::new("shift-backspace", Backspace, context),
            KeyBinding::new("delete", Delete, context),
            KeyBinding::new("alt-backspace", DeleteWordBackward, context),
            // Like Delete Line in JetBrains: the whole line.
            KeyBinding::new("cmd-backspace", DeleteLine, context),
            KeyBinding::new("enter", Newline, context),
            KeyBinding::new("shift-enter", Newline, context),
            KeyBinding::new("tab", Tab, context),
            KeyBinding::new("cmd-z", Undo, context),
            KeyBinding::new("cmd-shift-z", Redo, context),
            KeyBinding::new("cmd-c", Copy, context),
            KeyBinding::new("cmd-x", Cut, context),
            KeyBinding::new("cmd-v", Paste, context),
            KeyBinding::new("cmd-s", Save, context),
        ],
    );
}

/// Editor events, for those who observe the editor from outside (the find bar, the window).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorEvent {
    /// The document text changed: an edit, paste, IME, undo, redo.
    Edited,
    /// The selections or the cursors moved (plugins hear of it; an edit moves them too).
    SelectionsChanged,
    /// The document was written to disk.
    Saved,
    /// Saving failed: the reason (the window tells it in a notification).
    SaveFailed(SharedString),
}

/// How to scroll to the primary cursor on the next render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Autoscroll {
    /// Keep the cursor in the viewport with a margin of a few lines: ordinary movement and editing.
    Fit,
    /// If the cursor line is not visible, put it in the middle of the viewport: jumping to a match,
    /// to a line, to a project search result.
    Center,
    /// Put the cursor line in the middle of the viewport even if it is visible: the project search
    /// preview.
    Middle,
}

/// A jump's scroll gliding to its place ([`motion::SCROLL`]): go to definition, Back, the next
/// match or problem, go to line, Page Down, ⌘↓. Typing, the caret's own autoscroll and the wheel
/// never glide. [`Editor::scroll`] is always what is on screen — the popups anchored to the text and
/// the hosts that keep two sides together read it — and the glide moves it a step each frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Glide {
    pub(crate) from: f32,
    /// Where the view is going: what the next jump, Page Down or the caret's autoscroll count
    /// from.
    pub(crate) to: f32,
    pub(crate) since: Instant,
    /// The offset drawn last. Another one in [`Editor::scroll`] means something else scrolled —
    /// the wheel, the scrollbar, a host keeping two sides together — and the glide gives way.
    pub(crate) shown: f32,
}

impl Glide {
    /// A glide from `from` to `to`; `None` if there is nowhere to go. A way longer than `limit`
    /// (about a screen) starts that far before the target: the view jumps most of a long way and
    /// glides the last screen, where the eye can follow the text.
    pub(crate) fn new(from: f32, to: f32, limit: f32, now: Instant) -> Option<Self> {
        let limit = limit.max(0.);
        let from = to + (from - to).clamp(-limit, limit);
        ((from - to).abs() >= 0.5).then_some(Self {
            from,
            to,
            since: now,
            shown: from,
        })
    }

    /// The glide of a frame whose autoscroll moved the view's destination from `destination` to
    /// `target`: a jump glides there from `shown`, what is on screen; anything else that moved it
    /// (the caret, typing) takes the view there at once; otherwise `glide` goes on.
    pub(crate) fn next(
        glide: Option<Glide>,
        destination: f32,
        target: f32,
        jump: bool,
        shown: f32,
        limit: f32,
        now: Instant,
    ) -> Option<Glide> {
        if target == destination {
            glide.map(|glide| Glide {
                to: destination,
                ..glide
            })
        } else if jump {
            Glide::new(shown, target, limit, now)
        } else {
            None
        }
    }

    /// The offset at `t`, the curve's value (0 → 1).
    fn offset(&self, t: f32) -> f32 {
        motion::lerp(self.from, self.to, t)
    }

    /// The offset at `now`, and whether the glide has ended (at once with animations off).
    pub(crate) fn at(&self, now: Instant) -> (f32, bool) {
        let (t, done) = motion::SCROLL.at(now.saturating_duration_since(self.since));
        (if done { self.to } else { self.offset(t) }, done)
    }
}

/// Matches found by the find bar: in ascending order, non-overlapping; `active` is the current one
/// (drawn brighter). The editor owns them: it draws them and shifts them with its own edits until
/// fresh search results arrive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchHighlights {
    pub matches: Vec<std::ops::Range<usize>>,
    pub active: Option<usize>,
}

impl SearchHighlights {
    /// Shifts the matches by an edit; those that collapse to empty are removed.
    fn map(&mut self, changes: &ChangeSet) {
        let positions = self
            .matches
            .iter()
            .flat_map(|m| [(m.start, Assoc::After), (m.end, Assoc::Before)]);
        let mapped = changes.map_sorted(positions);
        let active = self.active.take();
        let mut matches = Vec::with_capacity(self.matches.len());
        for (i, &[start, end]) in mapped.as_chunks::<2>().0.iter().enumerate() {
            if start < end {
                if active == Some(i) {
                    self.active = Some(matches.len());
                }
                matches.push(start..end);
            }
        }
        self.matches = matches;
    }
}

/// A view of a single document: its own scroll, selection, and IME state.
pub struct Editor {
    pub(crate) document: Document,
    pub(crate) focus_handle: FocusHandle,
    /// Offset of the visible area, in pixels: what is on screen (mid-glide, the glide's step).
    pub(crate) scroll: Point<f32>,
    /// Scroll to the cursor on the next render.
    pub(crate) autoscroll: Option<Autoscroll>,
    /// A jump gliding to its place; `None` at rest.
    pub(crate) glide: Option<Glide>,
    /// The same jump gliding sideways, to a long line's far end ([`Editor::scroll`]`.x`; soft wraps
    /// off).
    pub(crate) glide_x: Option<Glide>,
    /// The next autoscroll is a jump's and glides: a range selected from outside
    /// ([`Editor::select_range`]), ⌘↑ / ⌘↓, Page Up / Page Down. Input clears it: what typing and
    /// the caret scroll happens at once.
    pub(crate) glide_next: bool,
    /// Text currently being typed through the IME (not yet committed).
    pub(crate) marked_range: Option<std::ops::Range<usize>>,
    pub(crate) layout: Option<LayoutCache>,
    /// The document's syntax highlighting and its background parsing.
    pub(crate) highlighter: Highlighter,
    /// Blink phase: the cursor is currently drawn.
    pub(crate) cursor_visible: bool,
    /// Blink timer; exists only while the editor is focused and the window is active.
    blink_task: Option<Task<()>>,
    selecting: bool,
    status: Option<SharedString>,
    /// Highlighting of the matches found by the find bar.
    pub(crate) search: SearchHighlights,
    /// Read-only (project search preview): no focus, no edits, and no mouse handling except the
    /// scroll wheel; clicks go to the parent.
    preview: bool,
    /// The document on its language servers, the main one first; empty without a server.
    pub(crate) lsp: Vec<crate::editor::lsp::LspDocument>,
    /// The window's language servers, once Workspace registered the editor: a document that gets a
    /// path later (Save As, rename) is opened on its server then.
    pub(crate) lsp_store: Option<gpui::WeakEntity<crate::editor::lsp::LspStore>>,
    /// The editor is drawn again when the language servers' state changes: the problems widget
    /// shows whether they settled, and a tab's editor is a cached view (it is drawn again only
    /// when notified).
    pub(crate) lsp_observation: Option<Subscription>,
    pub(crate) diagnostics: crate::editor::diagnostics::Diagnostics,
    pub(crate) completion: Option<crate::editor::completion::CompletionMenu>,
    pub(crate) hover: crate::editor::hover::HoverState,
    /// Read-only: the HEAD side of a diff — selectable and copyable, not editable.
    pub(crate) read_only: bool,
    /// A commit message field: no gutter and no current line; the placeholder shows while it is
    /// empty. `None` — a regular editor.
    pub(crate) message: Option<SharedString>,
    /// Git: the HEAD version of the document and the changed blocks against it (gutter markers).
    pub(crate) git: crate::editor::git_gutter::GitState,
    /// The window's plugins, once they know of the document: the context menu shows their items
    /// (part 8.2).
    pub(crate) plugins: Option<gpui::WeakEntity<crate::plugins::PluginStore>>,
    /// Annotations (blame) in the gutter and the gutter's menu.
    pub(crate) blame: crate::editor::blame::BlameState,
    /// The context menu over the text (the right button, ⇧F10).
    pub(crate) menu: editor_menu::MenuState,
    /// What a host view draws over this editor for one frame (the diff viewer: changed blocks and
    /// words): the host sets it before every render, the element takes it. An editor shown in its
    /// own tab gets none.
    pub(crate) frame_decorations: Option<std::rc::Rc<crate::editor::diff_view::Decorations>>,
    /// The text changes since the host last took them (`Some` — a host tracks positions through
    /// edits: the merge tool keeps its blocks on the lines they moved to). `None` — nothing is kept.
    pub(crate) recorded_changes: Option<Vec<TextChange>>,
    /// When the file was last written as far as this editor knows (opened, saved, reloaded): a
    /// newer time on disk means someone else changed it.
    pub(crate) disk_mtime: Option<std::time::SystemTime>,
    /// A Markdown file's layout and preview (part 10.4), once the editor has shown it in its tab.
    pub(crate) markdown: Option<crate::editor::markdown_preview::MarkdownState>,
    /// The display rows of the lines: soft wraps (part 10.5).
    pub(crate) wrap: crate::editor::wrap::WrapMap,
    /// Soft wraps as this editor's own choice (⌃⌥W); `None` — as Settings → Editor say for the
    /// file.
    pub(crate) soft_wrap: Option<bool>,
    /// The scrollbar's own state: when the thumb last showed, a drag in progress (part 10.5).
    pub(crate) scrollbar: crate::editor::scrollbar::ScrollbarState,
    /// What another program changed in the file (a reload), and when: tinted a moment, then the
    /// tint fades ([`motion::FADE`]). Gone with the next edit.
    pub(crate) reload_tint: Option<(std::ops::Range<usize>, Instant)>,
    /// ⌃⌥W: where the caret's row was on screen (pixels from the top of the view), to keep it there
    /// once the rows change; `None` — the line at the top stays instead.
    pub(crate) rewrap_caret: Option<f32>,
    /// When soft wraps were last turned on or off by hand: the rewrapped text fades in
    /// ([`motion::FADE`]).
    pub(crate) rewrapped: Option<Instant>,
    _subscriptions: Vec<Subscription>,
}

/// How long the tint of a reloaded change holds before it fades.
const RELOAD_TINT_HOLD: Duration = Duration::from_millis(700);

/// Document status for the window's status bar: position, cursors, language, line endings, and a
/// message (I/O error, etc.).
pub(crate) struct StatusInfo {
    pub message: Option<SharedString>,
    /// Line and column, 1-based.
    pub line: usize,
    pub column: usize,
    pub cursors: usize,
    pub language: String,
    pub line_ending: &'static str,
}

/// Where a position of the text before a reload is after it, `range` (of the old text) replaced
/// by `inserted` characters: before the change it stays, after it (or where text was only
/// inserted) it moves along, inside it keeps its offset within what is there now.
fn reloaded_position(pos: usize, range: &std::ops::Range<usize>, inserted: usize) -> usize {
    if pos >= range.end {
        pos - range.end + range.start + inserted
    } else if pos <= range.start {
        pos
    } else {
        pos.min(range.start + inserted)
    }
}

impl EventEmitter<EditorEvent> for Editor {}

impl Editor {
    pub fn new(document: Document, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        // Blinking is turned on and off together with focus and window activity.
        let subscriptions = vec![
            cx.on_focus(&focus_handle, window, Self::restart_blink),
            cx.on_blur(&focus_handle, window, Self::restart_blink),
            cx.observe_window_activation(window, Self::restart_blink),
            // A new theme means a new mapping of captures to its scopes.
            cx.observe_global::<Theme>(|this, cx| {
                this.highlighter.refresh_map(Theme::get(cx));
                crate::editor::markdown_preview::theme_changed(this, cx);
                cx.notify();
            }),
            // Plugins added or took away languages: the document's may have changed.
            cx.observe_global::<crate::base::contributions::Contributions>(Self::languages_changed),
        ];
        Self::build(document, focus_handle, false, subscriptions)
    }

    /// A commit message field: plain text in the code font, no gutter; `placeholder` shows while it
    /// is empty.
    pub fn message(
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut editor = Self::new(Document::from_text(""), window, cx);
        editor.message = Some(placeholder.into());
        editor
    }

    /// A read-only preview: a document with highlighting, but no focus, cursor, or edits.
    /// [`Editor::show_position`] shows the location, [`Editor::set_search_highlights`] the matches.
    pub fn preview(document: Document, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let subscriptions = vec![
            cx.observe_global::<Theme>(|this, cx| {
                this.highlighter.refresh_map(Theme::get(cx));
                cx.notify();
            }),
            cx.observe_global::<crate::base::contributions::Contributions>(Self::languages_changed),
        ];
        Self::build(document, focus_handle, true, subscriptions)
    }

    fn build(
        document: Document,
        focus_handle: FocusHandle,
        preview: bool,
        subscriptions: Vec<Subscription>,
    ) -> Self {
        let highlighter = Highlighter::new(document.path(), document.text());
        let mut editor = Self {
            document,
            focus_handle,
            scroll: point(0., 0.),
            autoscroll: Some(Autoscroll::Fit),
            glide: None,
            glide_x: None,
            glide_next: false,
            marked_range: None,
            layout: None,
            highlighter,
            cursor_visible: true,
            blink_task: None,
            selecting: false,
            status: None,
            search: SearchHighlights::default(),
            preview,
            lsp: Vec::new(),
            lsp_store: None,
            lsp_observation: None,
            diagnostics: Default::default(),
            completion: None,
            hover: Default::default(),
            read_only: false,
            message: None,
            git: Default::default(),
            plugins: None,
            blame: Default::default(),
            menu: Default::default(),
            frame_decorations: None,
            recorded_changes: None,
            disk_mtime: None,
            markdown: None,
            wrap: Default::default(),
            soft_wrap: None,
            scrollbar: Default::default(),
            reload_tint: None,
            rewrap_caret: None,
            rewrapped: None,
            _subscriptions: subscriptions,
        };
        editor.wrap.reset(editor.document.text());
        editor.disk_mtime = editor.document.path().and_then(file_mtime);
        // The first parse waits until the editor is drawn (`highlighter::in_sight`): a tab
        // restored out of sight costs no tree until it is shown.
        editor
    }

    /// Puts the cursor at `position` and scrolls so that its line is in the middle (in a preview
    /// the cursor isn't drawn; the line is highlighted as the current one).
    pub fn show_position(&mut self, position: usize, cx: &mut Context<Self>) {
        let position = position.min(self.document.text().len_chars());
        self.document.set_selection(Selection::point(position));
        self.autoscroll = Some(Autoscroll::Middle);
        self.glide_next = false;
        cx.emit(EditorEvent::SelectionsChanged);
        cx.notify();
    }

    /// [`Editor::show_position`] as a jump: the view glides there from where it is — the project
    /// search's preview moving between results in the same file.
    pub fn glide_to_position(&mut self, position: usize, cx: &mut Context<Self>) {
        self.show_position(position, cx);
        self.glide_next = true;
    }

    fn set_selection(&mut self, selection: Selection, cx: &mut Context<Self>) {
        self.document.set_selection(selection);
        self.marked_range = None;
        self.status = None;
        self.autoscroll = Some(Autoscroll::Fit);
        self.glide_next = false;
        self.pause_blink(cx);
        cx.emit(EditorEvent::SelectionsChanged);
        cx.notify();
    }

    /// Moves each selection using a function from `movement`.
    fn motion(&mut self, cx: &mut Context<Self>, f: impl Fn(&Rope, Range) -> Range) {
        let text = self.document.text().clone();
        let selection = self
            .document
            .selection()
            .transform(|range| f(&text, *range));
        self.set_selection(selection, cx);
    }

    pub(crate) fn apply(&mut self, tx: Transaction, kind: EditKind, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        if let Some(change) = self.document.apply(tx, kind) {
            self.text_changed(&[change], cx);
        }
        cx.emit(EditorEvent::SelectionsChanged);
        self.status = None;
        self.autoscroll = Some(Autoscroll::Fit);
        self.glide_next = false;
        self.pause_blink(cx);
        cx.notify();
    }

    /// Undo or Redo; `step` returns the text changes, or `None` if there is nowhere to step.
    fn history_step(
        &mut self,
        cx: &mut Context<Self>,
        step: impl FnOnce(&mut Document) -> Option<Vec<TextChange>>,
    ) {
        if self.read_only {
            return;
        }
        if let Some(changes) = step(&mut self.document) {
            self.text_changed(&changes, cx);
            cx.emit(EditorEvent::SelectionsChanged);
            self.marked_range = None;
            self.autoscroll = Some(Autoscroll::Fit);
            self.glide_next = false;
            self.pause_blink(cx);
            cx.notify();
        }
    }

    /// The text changed: the highlighter shifts the tree and starts a parse; the matches are
    /// shifted until fresh results arrive; subscribers are notified of the edit.
    fn text_changed(&mut self, changes: &[TextChange], cx: &mut Context<Self>) {
        self.reload_tint = None;
        self.wrap.edited(self.document.text(), changes);
        for change in changes {
            self.highlighter.edit(change);
            if !self.search.matches.is_empty() {
                self.search.map(&change.changes);
            }
            self.diagnostics.map(&change.changes);
        }
        crate::editor::lsp::text_changed(self, changes);
        crate::editor::lsp::schedule_pull(self, cx);
        crate::editor::completion::text_changed(self, changes);
        crate::editor::hover::text_changed(self);
        crate::editor::git_gutter::text_changed(self, changes, cx);
        crate::editor::blame::text_changed(self, changes, cx);
        if let Some(recorded) = &mut self.recorded_changes {
            recorded.extend(changes.iter().cloned());
        }
        highlighter::parse(self, ParseMode::AfterEdit, cx);
        crate::editor::markdown_preview::text_changed(self, cx);
        cx.emit(EditorEvent::Edited);
    }

    /// Whether the editor shows a Markdown file's layouts (part 10.4): an editor of its own tab —
    /// not the project search's preview, a message field, a side of a diff or of the merge tool
    /// (their hosts decorate them every frame), or read-only text.
    pub(crate) fn shows_layouts(&self) -> bool {
        !self.preview
            && self.message.is_none()
            && !self.read_only
            && self.frame_decorations.is_none()
            && self.recorded_changes.is_none()
    }

    /// Whether this editor's long lines wrap (part 10.5): a commit message's always; a side of a
    /// diff or of the merge tool and read-only text never (their hosts line them up by lines);
    /// otherwise the editor's own choice (⌃⌥W), else Settings → Editor for the file's name.
    pub(crate) fn soft_wrap_wanted(&self, cx: &App) -> bool {
        if self.message.is_some() {
            return true;
        }
        if !self.can_toggle_soft_wrap() {
            return false;
        }
        if let Some(on) = self.soft_wrap {
            return on;
        }
        let Some(name) = self
            .document
            .path()
            .and_then(Path::file_name)
            .and_then(|name| name.to_str())
        else {
            return false;
        };
        cx.try_global::<settings::Settings>().map_or_else(
            || {
                let masks = settings::EditorSettings::default().soft_wrap_files;
                crate::editor::wrap::matches_masks(&masks, name)
            },
            |settings| crate::editor::wrap::matches_masks(&settings.editor.soft_wrap_files, name),
        )
    }

    /// ⌃⌥W applies: not a commit message (it always wraps), not a side of a diff or of the merge
    /// tool, not read-only text.
    pub(crate) fn can_toggle_soft_wrap(&self) -> bool {
        self.message.is_none()
            && !self.read_only
            && self.frame_decorations.is_none()
            && self.recorded_changes.is_none()
    }

    /// ⌃⌥W: soft wraps on or off in this editor. The caret's row stays where it is on screen while
    /// the text rewraps around it (a caret out of sight leaves the line at the top where it is), and
    /// the rewrapped text fades in.
    fn toggle_soft_wrap(&mut self, _: &ToggleSoftWrap, _: &mut Window, cx: &mut Context<Self>) {
        if !self.can_toggle_soft_wrap() {
            return;
        }
        self.soft_wrap = Some(!self.soft_wrap_wanted(cx));
        let text = self.document.text();
        let head = self
            .document
            .selection()
            .primary()
            .head
            .min(text.len_chars());
        let on_screen = self.wrap.row_of(text, head) as f32 * theme::LINE_HEIGHT - self.scroll.y;
        let height = self
            .layout
            .as_ref()
            .map_or(0., |layout| f32::from(layout.text_bounds.size.height));
        self.rewrap_caret = (0. ..height).contains(&on_screen).then_some(on_screen);
        self.autoscroll = None;
        self.glide = None;
        self.glide_x = None;
        self.rewrapped = motion::enabled().then(Instant::now);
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

    fn page_lines(&self) -> usize {
        self.layout
            .as_ref()
            .map_or(20, |layout| layout.visible_lines().saturating_sub(1).max(1))
    }

    /// Page Up / Page Down: the view turns a page and the caret goes with it. The view glides, from
    /// wherever it is (a held key keeps it gliding); the caret is there at once.
    fn page(&mut self, dir: Direction, cx: &mut Context<Self>) {
        let lines = self.page_lines();
        let target = self.layout.as_ref().map(|layout| {
            let lh = f32::from(layout.line_height);
            let delta = lines as f32 * lh;
            let max = self.wrap.row_count().saturating_sub(1) as f32 * lh;
            let target = self.scroll_destination()
                + match dir {
                    Direction::Backward => -delta,
                    Direction::Forward => delta,
                };
            target.clamp(0., max)
        });
        self.vertical(dir, lines, false, cx);
        if let Some(y) = target {
            self.glide_to(y);
        }
        // At the end of the document the caret's autoscroll moves the view on: that glides too.
        self.glide_next = true;
    }

    /// ↑ / ↓ (`count` rows, Page Up / Page Down): by display rows when the lines wrap, keeping the
    /// caret's x; otherwise by lines, keeping its column.
    fn vertical(&mut self, dir: Direction, count: usize, extend: bool, cx: &mut Context<Self>) {
        if !self.wrap.laid_out() {
            return self.motion(cx, |text, range| {
                movement::move_vertically(text, range, dir, count, extend)
            });
        }
        let text = self.document.text().clone();
        let wrap = &mut self.wrap;
        let selection = self
            .document
            .selection()
            .transform(|range| wrap.move_vertically(&text, *range, dir, count, extend));
        self.set_selection(selection, cx);
    }

    /// Home: on a wrapped part of a line, first to the start of its row, then as on the line
    /// (the first non-blank character, column 0), as JetBrains IDEs do with soft wraps.
    fn home(&mut self, extend: bool, cx: &mut Context<Self>) {
        let text = self.document.text().clone();
        let wrap = &self.wrap;
        let selection = self.document.selection().transform(|range| {
            let head = range.head.min(text.len_chars());
            let line = text.char_to_line(head);
            let start = line_start(&text, line);
            let row = wrap.row_in_line(line, head - start);
            let span = wrap.row_span(&text, line, row);
            if row > 0 && head != start + span.start {
                range.put_cursor(start + span.start, extend)
            } else {
                movement::move_line_start(&text, *range, extend)
            }
        });
        self.set_selection(selection, cx);
    }

    /// End: on a row the line wraps after, first to the end of the row (before the wrap), then to
    /// the end of the line.
    fn end(&mut self, extend: bool, cx: &mut Context<Self>) {
        let text = self.document.text().clone();
        let wrap = &self.wrap;
        let selection = self.document.selection().transform(|range| {
            let head = range.head.min(text.len_chars());
            let line = text.char_to_line(head);
            let start = line_start(&text, line);
            let span = wrap.row_span(&text, line, wrap.row_in_line(line, head - start));
            let row_end = start + span.end.saturating_sub(1).max(span.start);
            if span.wraps && head != row_end {
                range.put_cursor(row_end, extend)
            } else {
                movement::move_line_end(&text, *range, extend)
            }
        });
        self.set_selection(selection, cx);
    }

    fn add_cursor(&mut self, dir: Direction, cx: &mut Context<Self>) {
        let text = self.document.text().clone();
        let selection = self.document.selection();
        let edge = match dir {
            Direction::Backward => selection.ranges()[0],
            Direction::Forward => *selection.ranges().last().unwrap(),
        };
        let new = if self.wrap.laid_out() {
            self.wrap
                .move_vertically(&text, Range::point(edge.head), dir, 1, false)
        } else {
            movement::move_vertically(&text, Range::point(edge.head), dir, 1, false)
        };
        let selection = self.document.selection();
        if new.head == edge.head {
            return;
        }
        let mut ranges = selection.ranges().to_vec();
        ranges.push(new);
        let primary = ranges.len() - 1;
        self.set_selection(Selection::new(ranges, primary), cx);
    }

    /// Esc: with several cursors, keep the primary one; with a selection, clear it. With nothing to
    /// clear, Esc goes up: Workspace will close the project search panel.
    fn cancel(&mut self, _: &Cancel, _: &mut Window, cx: &mut Context<Self>) {
        let selection = self.document.selection();
        if selection.len() == 1 && selection.primary().is_empty() {
            return cx.propagate();
        }
        let primary = self.document.selection().primary();
        let selection = if self.document.selection().len() > 1 {
            Selection::from_range(primary)
        } else {
            Selection::point(primary.head)
        };
        self.set_selection(selection, cx);
    }

    // --- Search and navigation: called by the find bar, project search, and go to line ---

    /// Highlights the matches that were found (in ascending order, non-overlapping).
    pub fn set_search_highlights(
        &mut self,
        matches: Vec<std::ops::Range<usize>>,
        active: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        self.search = SearchHighlights { matches, active };
        cx.notify();
    }

    pub fn clear_search_highlights(&mut self, cx: &mut Context<Self>) {
        if self.search != SearchHighlights::default() {
            self.search = SearchHighlights::default();
            cx.notify();
        }
    }

    pub fn search_highlights(&self) -> &SearchHighlights {
        &self.search
    }

    pub fn set_active_match(&mut self, active: Option<usize>, cx: &mut Context<Self>) {
        if self.search.active != active {
            self.search.active = active;
            cx.notify();
        }
    }

    /// Position for a line (0-based) and a column in characters; past the edge, the end of the line
    /// or of the document.
    pub fn position(&self, line: usize, column: usize) -> usize {
        let text = self.document.text();
        let line = line.min(text.len_lines() - 1);
        line_start(text, line) + column.min(line_len(text, line))
    }

    /// Selects a range (cursor at the end) and scrolls to it: if it is not visible, to the middle
    /// of the viewport. The view glides there, as after a jump; the find bar's incremental search,
    /// which follows typing, takes it there at once ([`Editor::scroll_instantly`]).
    pub fn select_range(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) {
        self.select_ranges(vec![range], 0, cx);
    }

    /// The caret put at `position` by a click — the right button, ⌘-click: on the input path, so
    /// the view only keeps it in sight, at once, as a left click does (no recentering glide).
    pub(crate) fn click_caret(&mut self, position: usize, cx: &mut Context<Self>) {
        self.set_selection(Selection::point(position), cx);
    }

    /// Several selections at once (for example, all found matches); scrolls to `primary`.
    pub fn select_ranges(
        &mut self,
        ranges: Vec<std::ops::Range<usize>>,
        primary: usize,
        cx: &mut Context<Self>,
    ) {
        if ranges.is_empty() {
            return;
        }
        let ranges = ranges
            .into_iter()
            .map(|r| Range::new(r.start, r.end))
            .collect();
        self.set_selection(Selection::new(ranges, primary), cx);
        self.autoscroll = Some(Autoscroll::Center);
        self.glide_next = true;
    }

    // --- Gliding jumps ---

    /// Where a jump counts from: where the view is going if it glides, otherwise where it is.
    pub(crate) fn scroll_destination(&self) -> f32 {
        self.glide.map_or(self.scroll.y, |glide| glide.to)
    }

    /// The pending scroll to the selection takes the view there at once instead of gliding: for
    /// what follows typing, as the find bar's incremental search.
    pub fn scroll_instantly(&mut self) {
        self.glide_next = false;
    }

    /// Scrolls to the offset `y` as a jump: gliding from where the view is now, or a new target for
    /// a glide on its way. Before the editor was first drawn (a file just opened) and with
    /// animations off, at once.
    pub(crate) fn glide_to(&mut self, y: f32) {
        let limit = self
            .layout
            .as_ref()
            .filter(|_| motion::enabled())
            .map(|layout| f32::from(layout.text_bounds.size.height));
        self.glide = limit.and_then(|limit| Glide::new(self.scroll.y, y, limit, Instant::now()));
        self.scroll.y = self.glide.map_or(y, |glide| glide.from);
    }

    /// This frame's step of a glide, taken before anything reads the scroll: the popups anchored to
    /// the text are drawn where the text is, and a host keeping two sides together (the diff
    /// viewer, the merge tool) follows this frame's step, not the last one. The element asks for
    /// the next frame.
    pub(crate) fn advance_glide(&mut self) {
        let now = Instant::now();
        if let Some(glide) = self.glide_x {
            // Something else scrolled (the wheel, the scrollbar, a host): it wins.
            if glide.shown != self.scroll.x {
                self.glide_x = None;
            } else {
                let (x, done) = glide.at(now);
                self.scroll.x = x;
                self.glide_x = (!done).then_some(Glide { shown: x, ..glide });
            }
        }
        let Some(glide) = self.glide else {
            return;
        };
        if glide.shown != self.scroll.y {
            self.glide = None;
            return;
        }
        let (y, done) = glide.at(now);
        self.scroll.y = y;
        self.glide = (!done).then_some(Glide { shown: y, ..glide });
    }

    /// What to search for on Cmd+F: the primary selection if it is on a single line, and the word
    /// under the cursor if there is no selection.
    pub fn search_seed(&self) -> Option<String> {
        let text = self.document.text();
        let primary = self.document.selection().primary();
        let range = if primary.is_empty() {
            let word = movement::word_range_at(text, primary.head);
            let is_word = word.from() < text.len_chars()
                && char_class(text.char(word.from())) == CharClass::Word;
            if !is_word {
                return None;
            }
            word
        } else {
            primary
        };
        let seed = text.slice(range.from()..range.to()).to_string();
        let single_line = !seed.contains(['\n', '\r']);
        (single_line && !seed.trim().is_empty()).then_some(seed)
    }

    /// Replaces ranges with texts in a single edit: one undo step. Ranges must be in ascending
    /// order and non-overlapping.
    pub fn replace_ranges(
        &mut self,
        edits: Vec<(std::ops::Range<usize>, String)>,
        cx: &mut Context<Self>,
    ) {
        if edits.is_empty() {
            return;
        }
        let changes = edits
            .into_iter()
            .map(|(range, text)| (range.start, range.end, Some(text)));
        let tx = Transaction::change(self.document.text(), changes);
        self.apply(tx, EditKind::Other, cx);
    }

    // --- Clipboard ---

    fn selected_text(&self) -> Option<String> {
        let text = self.document.text();
        let parts: Vec<String> = self
            .document
            .selection()
            .iter()
            .filter(|range| !range.is_empty())
            .map(|range| text.slice(range.from()..range.to()).to_string())
            .collect();
        (!parts.is_empty()).then(|| parts.join(self.document.line_ending()))
    }

    /// Whole lines under the cursors: Copy/Cut with no selection operate on the line.
    fn line_selection(&self) -> Selection {
        let text = self.document.text();
        self.document.selection().transform(|range| {
            let first = text.char_to_line(range.from());
            let last = text.char_to_line(range.to());
            let end = if last + 1 < text.len_lines() {
                line_start(text, last + 1)
            } else {
                text.len_chars()
            };
            Range::new(line_start(text, first), end)
        })
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        let text = self.selected_text().unwrap_or_else(|| {
            let lines = self.line_selection();
            let rope = self.document.text();
            lines
                .iter()
                .map(|r| rope.slice(r.from()..r.to()).to_string())
                .collect()
        });
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        self.copy(&Copy, window, cx);
        let selection = match self.selected_text() {
            Some(_) => self.document.selection().clone(),
            None => self.line_selection(),
        };
        let tx = edit::insert_text(self.document.text(), &selection, "");
        self.apply(tx, EditKind::Other, cx);
    }

    fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        let Some(clipboard) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        let text = clipboard.replace("\r\n", "\n");
        let text = match self.document.line_ending() {
            "\n" => text,
            ending => text.replace('\n', ending),
        };
        self.edit(EditKind::Other, cx, |rope, sel| {
            edit::insert_text(rope, sel, &text)
        });
    }

    // --- File ---

    /// Saves the document; without a path, goes through "Save As". The result can be awaited:
    /// `true` means the document was written to disk.
    pub fn save(&mut self, cx: &mut Context<Self>) -> Task<bool> {
        if self.read_only || self.message.is_some() {
            return Task::ready(false);
        }
        if self.document.path().is_some() {
            Task::ready(self.save_now(cx))
        } else {
            self.save_as(cx)
        }
    }

    fn save_now(&mut self, cx: &mut Context<Self>) -> bool {
        let saved = match self.document.save() {
            Ok(()) => {
                self.disk_mtime = self.document.path().and_then(file_mtime);
                crate::editor::lsp::saved(self);
                self.status = Some(tr("Saved").into());
                cx.emit(EditorEvent::Saved);
                true
            }
            Err(err) => {
                self.status = Some(trf("Save failed: {0}", &[&err]).into());
                cx.emit(EditorEvent::SaveFailed(err.to_string().into()));
                false
            }
        };
        cx.notify();
        saved
    }

    /// `false` means the user canceled the file selection or the write failed.
    fn save_as(&mut self, cx: &mut Context<Self>) -> Task<bool> {
        let directory = std::env::current_dir().unwrap_or_default();
        let path = cx.prompt_for_new_path(&directory, Some("untitled.txt"));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = path.await else {
                return false;
            };
            this.update(cx, |this, cx| this.save_to(path, cx))
                .unwrap_or(false)
        })
    }

    /// Binds the document to `path` and saves it.
    pub(crate) fn save_to(&mut self, path: PathBuf, cx: &mut Context<Self>) -> bool {
        self.set_path(path, cx);
        self.save_now(cx)
    }

    /// Binds the document to `path` without writing to disk: for "Save As" and for a file renamed
    /// or moved in the file tree. Changing the extension may change the language, in which case
    /// highlighting is set up anew and parsed in the background.
    pub fn set_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.highlighter.set_path(&path, self.document.text()) {
            highlighter::parse(self, ParseMode::Background, cx);
        }
        self.document.set_path(path);
        crate::editor::lsp::path_changed(self, cx);
        crate::editor::git_gutter::path_changed(self, cx);
        crate::editor::blame::path_changed(self, cx);
        cx.notify();
    }

    /// Highlights the text as the language of `path` without binding the document to it: the HEAD
    /// side of a diff looks like the file but is never saved.
    pub fn set_highlight_path(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        if self.highlighter.set_path(path, self.document.text()) {
            highlighter::parse(self, ParseMode::Background, cx);
        }
        cx.notify();
    }

    /// The file changed on disk: the text takes its content as one edit (⌘Z brings the old text
    /// back) and the document counts as saved. `false` — the text was already the same.
    /// The registered languages changed (a language plugin turned on or off, installed,
    /// removed): the document looks its language up again and is parsed with the new one.
    fn languages_changed(&mut self, cx: &mut Context<Self>) {
        let path = self.document.path().map(Path::to_path_buf);
        if self
            .highlighter
            .languages_changed(path.as_deref(), self.document.text())
        {
            highlighter::parse(self, ParseMode::Background, cx);
        }
        cx.notify();
    }

    pub fn reload(&mut self, content: &str, cx: &mut Context<Self>) -> bool {
        if self.read_only {
            return false;
        }
        self.disk_mtime = self.document.path().and_then(file_mtime);
        let new = Rope::from_str(content);
        let Some((range, text)) = super::rename::difference(self.document.text(), &new) else {
            return false;
        };
        // Neither the cursor nor the text on screen jumps to the change: lines added or removed
        // above them move the caret and the view along, so the line at the top stays there.
        let inserted = text.chars().count();
        let old = self.document.text().clone();
        let selection = self.document.selection().transform(|r| {
            Range::new(
                reloaded_position(r.anchor, &range, inserted),
                reloaded_position(r.head, &range, inserted),
            )
            .with_goal_column(r.goal_column)
        });
        let mut top = crate::editor::wrap::Anchor::of(&self.wrap, self.scroll.y);
        let top_start = line_start(&old, top.line.min(old.len_lines() - 1));
        let changed = range.start..range.start + inserted;
        self.replace_ranges(vec![(range.clone(), text)], cx);
        self.document.set_selection(selection);
        self.document.mark_saved();
        // The text is the file's now, as after a save: servers that check on save (rust-analyzer's
        // `cargo check`) check it again — a file Claude fixed doesn't keep its old errors.
        crate::editor::lsp::saved(self);
        let new = self.document.text();
        top.line =
            new.char_to_line(reloaded_position(top_start, &range, inserted).min(new.len_chars()));
        self.scroll.y = top.offset(&self.wrap);
        self.glide = None;
        self.autoscroll = None;
        // What changed is tinted a moment, then fades: the eye finds what Claude wrote.
        if inserted > 0 && motion::enabled() {
            self.reload_tint = Some((changed, Instant::now()));
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(RELOAD_TINT_HOLD).await;
                this.update(cx, |_, cx| cx.notify()).ok();
            })
            .detach();
        }
        cx.notify();
        true
    }

    /// How opaque the tint of a reloaded change is now, 1 → 0: it holds, then fades
    /// ([`motion::FADE`]), asking for frames only while it fades; `None` once it has.
    pub(crate) fn reload_tint_alpha(since: Instant, window: &Window) -> Option<f32> {
        let start = since + RELOAD_TINT_HOLD;
        if Instant::now() < start {
            return Some(1.);
        }
        let faded = motion::animate(start, motion::FADE, window);
        (faded < 1.).then_some(1. - faded)
    }

    /// A status bar message, until the next edit or cursor movement.
    pub fn show_status(&mut self, message: SharedString, cx: &mut Context<Self>) {
        self.status = Some(message);
        cx.notify();
    }

    // --- Cursor blinking ---

    /// Called when focus or window activity changes: the cursor is shown immediately, and the blink
    /// timer exists only while the editor is focused and the window is active.
    fn restart_blink(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let blinking = self.focus_handle.is_focused(window) && window.is_window_active();
        self.cursor_visible = true;
        self.blink_task = theme::CURSOR_BLINK
            .filter(|_| blinking)
            .map(|period| Self::blink(period, cx));
        cx.notify();
    }

    /// An edit or movement: the cursor is shown immediately, and the next blink comes after a full
    /// period. That is why the cursor doesn't blink while typing.
    fn pause_blink(&mut self, cx: &mut Context<Self>) {
        self.cursor_visible = true;
        if self.blink_task.is_some()
            && let Some(period) = theme::CURSOR_BLINK
        {
            self.blink_task = Some(Self::blink(period, cx));
        }
    }

    fn blink(period: Duration, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(period).await;
                let toggled = this.update(cx, |this, cx| {
                    this.cursor_visible = !this.cursor_visible;
                    cx.notify();
                });
                if toggled.is_err() {
                    break;
                }
            }
        })
    }

    // --- Mouse ---

    fn position_for_mouse(&self, position: Point<Pixels>) -> Option<usize> {
        let layout = self.layout.as_ref()?;
        Some(layout.position_for_point(self.document.text(), position))
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        // A click stops a glide where it is: the view under the mouse is the one clicked.
        self.glide = None;
        self.glide_x = None;
        if crate::editor::navigation::cmd_click(self, event, window, cx)
            || crate::editor::git_gutter::mouse_down(self, event, window, cx)
            || crate::editor::blame::mouse_down(self, event, window, cx)
        {
            return;
        }
        let Some(pos) = self.position_for_mouse(event.position) else {
            return;
        };
        let text = self.document.text();
        let selection = self.document.selection();
        let selection = match event.click_count {
            2 => Selection::from_range(movement::word_range_at(text, pos)),
            3.. => {
                let line = text.char_to_line(pos);
                let end = if line + 1 < text.len_lines() {
                    line_start(text, line + 1)
                } else {
                    text.len_chars()
                };
                Selection::single(line_start(text, line), end)
            }
            _ if event.modifiers.shift => {
                Selection::from_range(selection.primary().put_cursor(pos, true))
            }
            _ if event.modifiers.alt => {
                let mut ranges = selection.ranges().to_vec();
                ranges.push(Range::point(pos));
                let primary = ranges.len() - 1;
                Selection::new(ranges, primary)
            }
            _ => Selection::point(pos),
        };
        self.selecting = true;
        self.set_selection(selection, cx);
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        crate::editor::hover::mouse_moved(self, event, cx);
        crate::editor::blame::mouse_moved(self, event, cx);
        if !self.selecting || event.pressed_button != Some(MouseButton::Left) {
            self.selecting = false;
            return;
        }
        let Some(pos) = self.position_for_mouse(event.position) else {
            return;
        };
        let selection = self.document.selection();
        let primary = selection.primary().put_cursor(pos, true);
        let mut ranges = selection.ranges().to_vec();
        ranges[selection.primary_index()] = primary;
        let index = selection.primary_index();
        self.set_selection(Selection::new(ranges, index), cx);
    }

    fn on_scroll(&mut self, event: &ScrollWheelEvent, _: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(theme::LINE_HEIGHT));
        self.scroll.x -= f32::from(delta.x);
        self.scroll.y -= f32::from(delta.y);
        self.autoscroll = None;
        // The wheel takes over from a glide, from where the view is.
        self.glide = None;
        self.glide_x = None;
        cx.notify();
    }

    // --- Display ---

    /// The window status bar for this editor: Workspace draws it at the bottom of the window, below
    /// the panels. What to show in the window status bar about this document (drawn by Workspace).
    pub(crate) fn status_info(&self) -> StatusInfo {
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
        }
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

    /// The range the IME replaces: an explicitly given one, the current composition, or the
    /// selection.
    fn input_range(
        &self,
        range_utf16: Option<Utf16Range<usize>>,
    ) -> Option<std::ops::Range<usize>> {
        range_utf16
            .map(|r| self.char_range(&r))
            .or_else(|| self.marked_range.clone())
    }
}

/// When a file was last modified; `None` if it can't be read.
pub(crate) fn file_mtime(path: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

impl EntityInputHandler for Editor {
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
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.read_only {
            return;
        }
        let kind = if new_text.contains('\n') {
            EditKind::Other
        } else {
            EditKind::Insert
        };
        let tx = match self.input_range(range_utf16) {
            Some(range) => {
                let text = self.document.text();
                let end = range.start + new_text.chars().count();
                Transaction::change(text, [(range.start, range.end, Some(new_text.to_owned()))])
                    .with_selection(Selection::point(end))
            }
            // Without an explicit range, we type at all cursors.
            None => edit::insert_text(self.document.text(), self.document.selection(), new_text),
        };
        self.marked_range = None;
        self.apply(tx, kind, cx);
        crate::editor::completion::typed(self, new_text, window, cx);
    }

    /// Intermediate IME text (for example, typing CJK characters, or "ё" via long press).
    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Utf16Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Utf16Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.read_only {
            return;
        }
        let primary = self.document.selection().primary();
        let range = self
            .input_range(range_utf16)
            .unwrap_or(primary.from()..primary.to());
        let len = new_text.chars().count();
        // The selection inside the IME composition comes in UTF-16, relative to its start.
        let selected = new_selected_range_utf16
            .map(|r| {
                let chars: Vec<usize> = new_text
                    .chars()
                    .scan(0, |utf16, c| {
                        let at = *utf16;
                        *utf16 += c.len_utf16();
                        Some(at)
                    })
                    .collect();
                let to_char = |u: usize| chars.partition_point(|&at| at < u);
                range.start + to_char(r.start)..range.start + to_char(r.end)
            })
            .unwrap_or(range.start + len..range.start + len);

        let tx = Transaction::change(
            self.document.text(),
            [(range.start, range.end, Some(new_text.to_owned()))],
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
        let range = self.char_range(&range_utf16);
        self.layout
            .as_ref()?
            .bounds_for_position(self.document.text(), range.start)
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let pos = self.position_for_mouse(point)?;
        Some(self.document.text().char_to_utf16_cu(pos))
    }
}

impl Focusable for Editor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use Direction::{Backward, Forward};
        self.advance_glide();
        let ui = Theme::ui(cx);
        // A Markdown file: Editor Only, Editor and Preview, or Preview Only (part 10.4).
        let markdown = crate::editor::markdown_preview::layout(self, cx);
        if markdown == Some(MarkdownLayout::Preview) {
            return crate::editor::markdown_preview::render_preview_only(self, window, cx);
        }
        // The text is on screen: its highlighting is wanted.
        highlighter::in_sight(self, cx);
        // Popups take over some keys while they are shown: the completion menu (↑↓, ↵, ⇥, esc)
        // and the hover (esc).
        let mut key_context = gpui::KeyContext::default();
        key_context.add("Editor");
        crate::editor::completion::extend_key_context(self, &mut key_context);
        crate::editor::hover::extend_key_context(self, window, &mut key_context);
        crate::editor::git_gutter::extend_key_context(self, &mut key_context);
        let root = div().key_context(key_context);
        // The preview doesn't take focus: otherwise a click on it would pull input away from the
        // search field.
        let root = if self.preview {
            root
        } else {
            root.track_focus(&self.focus_handle)
        };
        root.size_full()
            .flex()
            .flex_col()
            .text_color(ui.foreground)
            .font_family(theme::code_font())
            .text_size(px(theme::FONT_SIZE))
            // Movement
            .on_action(cx.listener(|this, _: &MoveLeft, _, cx| {
                this.motion(cx, |t, r| {
                    movement::move_horizontally(t, r, Backward, false)
                })
            }))
            .on_action(cx.listener(|this, _: &MoveRight, _, cx| {
                this.motion(cx, |t, r| movement::move_horizontally(t, r, Forward, false))
            }))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| this.vertical(Backward, 1, false, cx)))
            .on_action(
                cx.listener(|this, _: &MoveDown, _, cx| this.vertical(Forward, 1, false, cx)),
            )
            .on_action(cx.listener(|this, _: &SelectLeft, _, cx| {
                this.motion(cx, |t, r| movement::move_horizontally(t, r, Backward, true))
            }))
            .on_action(cx.listener(|this, _: &SelectRight, _, cx| {
                this.motion(cx, |t, r| movement::move_horizontally(t, r, Forward, true))
            }))
            .on_action(
                cx.listener(|this, _: &SelectUp, _, cx| this.vertical(Backward, 1, true, cx)),
            )
            .on_action(
                cx.listener(|this, _: &SelectDown, _, cx| this.vertical(Forward, 1, true, cx)),
            )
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
            .on_action(cx.listener(|this, _: &MoveLineStart, _, cx| this.home(false, cx)))
            .on_action(cx.listener(|this, _: &MoveLineEnd, _, cx| this.end(false, cx)))
            .on_action(cx.listener(|this, _: &SelectLineStart, _, cx| this.home(true, cx)))
            .on_action(cx.listener(|this, _: &SelectLineEnd, _, cx| this.end(true, cx)))
            // The start and the end of the document are jumps: the view glides there.
            .on_action(cx.listener(|this, _: &MoveDocumentStart, _, cx| {
                this.set_selection(Selection::point(0), cx);
                this.glide_next = true;
            }))
            .on_action(cx.listener(|this, _: &MoveDocumentEnd, _, cx| {
                let end = this.document.text().len_chars();
                this.set_selection(Selection::point(end), cx);
                this.glide_next = true;
            }))
            .on_action(cx.listener(|this, _: &SelectDocumentStart, _, cx| {
                this.motion(cx, |_, r| movement::move_document_start(r, true));
                this.glide_next = true;
            }))
            .on_action(cx.listener(|this, _: &SelectDocumentEnd, _, cx| {
                this.motion(cx, |t, r| movement::move_document_end(t, r, true));
                this.glide_next = true;
            }))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| this.page(Backward, cx)))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| this.page(Forward, cx)))
            .on_action(cx.listener(|this, _: &AddCursorAbove, _, cx| this.add_cursor(Backward, cx)))
            .on_action(cx.listener(|this, _: &AddCursorBelow, _, cx| this.add_cursor(Forward, cx)))
            .on_action(cx.listener(Self::toggle_soft_wrap))
            .on_action(cx.listener(Self::cancel))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                let end = this.document.text().len_chars();
                this.set_selection(Selection::single(0, end), cx)
            }))
            // Edit
            .on_action(cx.listener(|this, _: &Backspace, _, cx| {
                this.edit(EditKind::Delete, cx, edit::delete_backward)
            }))
            .on_action(cx.listener(|this, _: &Delete, _, cx| {
                this.edit(EditKind::Delete, cx, edit::delete_forward)
            }))
            .on_action(cx.listener(|this, _: &DeleteWordBackward, _, cx| {
                this.edit(EditKind::Other, cx, edit::delete_word_backward)
            }))
            .on_action(cx.listener(|this, _: &DeleteLine, _, cx| {
                this.edit(EditKind::Other, cx, edit::delete_lines)
            }))
            .on_action(cx.listener(|this, _: &Newline, _, cx| {
                let ending = this.document.line_ending();
                this.edit(EditKind::Other, cx, |t, s| {
                    edit::insert_newline(t, s, ending)
                })
            }))
            .on_action(cx.listener(|this, _: &Tab, _, cx| {
                this.edit(EditKind::Insert, cx, |t, s| {
                    edit::insert_tab(t, s, theme::TAB_WIDTH)
                })
            }))
            .on_action(cx.listener(|this, _: &Undo, _, cx| this.history_step(cx, Document::undo)))
            .on_action(cx.listener(|this, _: &Redo, _, cx| this.history_step(cx, Document::redo)))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::paste))
            // File
            .on_action(cx.listener(|this, _: &Save, _, cx| this.save(cx).detach()))
            // Language server features register their own actions.
            .map(|root| crate::editor::diagnostics::actions(root, cx))
            .map(|root| crate::editor::completion::actions(root, self, cx))
            .map(|root| crate::editor::hover::actions(root, self, cx))
            .map(|root| crate::editor::git_gutter::actions(root, self, cx))
            .map(|root| crate::editor::blame::actions(root, self, cx))
            .map(|root| crate::editor::code_actions::actions(root, self, cx))
            .map(|root| editor_menu::actions(root, self, cx))
            .when(markdown.is_some(), |root| {
                crate::editor::markdown_preview::layout_actions(root, cx)
            })
            .child({
                let text_area = div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .when(!self.preview, |area| {
                        area.cursor(CursorStyle::IBeam)
                            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(|this, event, window, cx| {
                                    editor_menu::secondary_click(this, event, window, cx)
                                }),
                            )
                            .on_mouse_move(cx.listener(Self::on_mouse_move))
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(|this, _, _, _| this.selecting = false),
                            )
                    })
                    .on_scroll_wheel(cx.listener(Self::on_scroll))
                    .child(EditorElement::new(cx.entity()))
                    .children(crate::editor::scrollbar::render(self, window, cx));
                match markdown {
                    Some(layout) => crate::editor::markdown_preview::render_with_text(
                        self,
                        text_area.into_any_element(),
                        layout,
                        window,
                        cx,
                    ),
                    None => text_area.into_any_element(),
                }
            })
            .children(crate::editor::completion::render(self, window, cx))
            .children(crate::editor::hover::render(self, window, cx))
            .children(crate::editor::git_gutter::render(self, window, cx))
            .children(crate::editor::blame::render(self, window, cx))
            .children(crate::editor::code_actions::render(self, window, cx))
            .children(editor_menu::render(self))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn highlights(matches: &[(usize, usize)], active: Option<usize>) -> SearchHighlights {
        SearchHighlights {
            matches: matches.iter().map(|&(start, end)| start..end).collect(),
            active,
        }
    }

    /// An edit of a document of length `len`: `(from, to, insertion)`.
    fn mapped(
        search: &SearchHighlights,
        len: usize,
        changes: Vec<(usize, usize, Option<&str>)>,
    ) -> SearchHighlights {
        let changes = changes
            .into_iter()
            .map(|(from, to, text)| (from, to, text.map(str::to_string)));
        let mut search = search.clone();
        search.map(&ChangeSet::from_changes(len, changes));
        search
    }

    #[test]
    fn matches_shift_with_edits_before_them() {
        // "ab foo cd foo": the matches of foo are 3..6 and 10..13.
        let search = highlights(&[(3, 6), (10, 13)], Some(1));
        let got = mapped(&search, 13, vec![(0, 0, Some("xx"))]);
        assert_eq!(got, highlights(&[(5, 8), (12, 15)], Some(1)));
    }

    #[test]
    fn text_typed_at_match_edges_is_not_highlighted() {
        let search = highlights(&[(3, 6)], Some(0));
        let got = mapped(&search, 13, vec![(3, 3, Some("<")), (6, 6, Some(">"))]);
        assert_eq!(got, highlights(&[(4, 7)], Some(0)));
    }

    #[test]
    fn deleted_matches_disappear_and_active_follows_its_match() {
        let search = highlights(&[(3, 6), (10, 13)], Some(1));
        // The first match was deleted entirely: the current one is now the first in order.
        let got = mapped(&search, 13, vec![(2, 7, None)]);
        assert_eq!(got, highlights(&[(5, 8)], Some(0)));
        // The current match was deleted: there is no current match.
        let got = mapped(&search, 13, vec![(9, 13, None)]);
        assert_eq!(got, highlights(&[(3, 6)], None));
    }

    #[test]
    fn a_long_glide_starts_a_screen_before_its_target() {
        let now = Instant::now();
        let down = Glide::new(0., 10_000., 600., now).unwrap();
        assert_eq!((down.from, down.to, down.shown), (9_400., 10_000., 9_400.));
        let up = Glide::new(10_000., 0., 600., now).unwrap();
        assert_eq!(up.from, 600.);
        // Within a screen, the whole way.
        assert_eq!(Glide::new(100., 500., 600., now).unwrap().from, 100.);
        // Nowhere to go: no glide.
        assert_eq!(Glide::new(300., 300.2, 600., now), None);
    }

    #[test]
    fn a_glide_moves_from_its_start_to_its_target_and_ends_there() {
        let now = Instant::now();
        let glide = Glide::new(100., 500., 600., now).unwrap();
        assert_eq!(glide.offset(0.), 100.);
        assert_eq!(glide.offset(motion::SCROLL.ease(0.5)), {
            100. + 400. * motion::SCROLL.ease(0.5)
        });
        assert_eq!(glide.offset(1.), 500.);
        // Past its duration (or with animations off) it is done, at its target.
        let late = now + motion::SCROLL.duration() + Duration::from_millis(1);
        assert_eq!(glide.at(late), (500., true));
    }

    #[test]
    fn a_new_jump_glides_on_from_what_is_on_screen() {
        let now = Instant::now();
        let glide = Glide::new(0., 400., 600., now).map(|glide| Glide {
            shown: 250.,
            ..glide
        });
        let next = Glide::next(glide, 400., 800., true, 250., 600., now).unwrap();
        assert_eq!((next.from, next.to), (250., 800.));
        // Its target already in view: the glide goes on as it was.
        assert_eq!(Glide::next(glide, 400., 400., true, 250., 600., now), glide);
        // The caret or typing moved the view: at once, no glide.
        assert_eq!(Glide::next(glide, 400., 430., false, 250., 600., now), None);
        // A document that got shorter pulls the target in.
        let pulled = Glide::next(glide, 380., 380., false, 250., 600., now).unwrap();
        assert_eq!(pulled.to, 380.);
    }

    #[test]
    fn edits_inside_a_match_resize_it() {
        let search = highlights(&[(3, 6)], None);
        let got = mapped(&search, 13, vec![(4, 5, Some("ooo"))]);
        assert_eq!(got, highlights(&[(3, 8)], None));
    }
}

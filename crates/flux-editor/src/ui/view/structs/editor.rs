use std::rc::Rc;
use std::time::Instant;

use flux_core::{Document, TextChange};
use gpui::{EntityId, FocusHandle, Point, SharedString, Subscription, Task};

use crate::editor_menu;
use crate::element::LayoutCache;
use crate::highlighter::Highlighter;
use crate::model::view::{Autoscroll, Glide, SearchHighlights};
use crate::ui::view::Sight;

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
    /// The text on screen.
    pub(crate) layout: Option<Rc<LayoutCache>>,
    /// Whose view the scroll, the rows and the layout are of: `None` — the editor's own tab, `Some` —
    /// a host that shows the editor as a part of itself (a diff). In sight twice, the view pressed
    /// last is in front, and the other one waits in `sights`.
    pub(crate) host: Option<EntityId>,
    /// The view being drawn isn't the one in front: no keyboard, caret or popups in it.
    pub(crate) behind: bool,
    /// No scrollbar: the other side of a diff has it for both.
    pub(crate) no_scrollbar: bool,
    /// How wide the text beside it is, which a host scrolls together with this one: sideways, the view
    /// goes as far.
    pub(crate) reach: f32,
    /// The host wraps the lines itself, before the text is drawn ([`Editor::wrap_for_host`]).
    pub(crate) host_wraps: bool,
    pub(in crate::ui::view) sights: Vec<(Option<EntityId>, Sight)>,
    /// Who drew the editor in the last frame, and whether that frame's list is complete.
    pub(in crate::ui::view) seen: Vec<Option<EntityId>>,
    pub(in crate::ui::view) seen_over: bool,
    /// The views of the frame before: until every one of this frame is known.
    pub(in crate::ui::view) seen_before: Vec<Option<EntityId>>,
    /// The document's syntax highlighting and its background parsing.
    pub(crate) highlighter: Highlighter,
    /// Blink phase: the cursor is currently drawn.
    pub(crate) cursor_visible: bool,
    /// Blink timer; exists only while the editor is focused and the window is active.
    pub(in crate::ui::view) blink_task: Option<Task<()>>,
    pub(in crate::ui) selecting: bool,
    pub(in crate::ui::view) status: Option<SharedString>,
    /// Highlighting of the matches found by the find bar.
    pub(crate) search: SearchHighlights,
    /// Read-only (project search preview): no focus, no edits, and no mouse handling except the
    /// scroll wheel; clicks go to the parent.
    pub(in crate::ui) preview: bool,
    /// The document on its language servers, the main one first; empty without a server.
    pub(crate) lsp: Vec<crate::lsp::LspDocument>,
    /// The window's language servers, once Workspace registered the editor: a document that gets a
    /// path later (Save As, rename) is opened on its server then.
    pub(crate) lsp_store: Option<gpui::WeakEntity<crate::lsp::LspStore>>,
    /// The editor is drawn again when the language servers' state changes: the problems widget
    /// shows whether they settled, and a tab's editor is a cached view (it is drawn again only
    /// when notified).
    pub(crate) lsp_observation: Option<Subscription>,
    pub(crate) diagnostics: crate::diagnostics::Diagnostics,
    pub(crate) completion: Option<crate::completion::CompletionMenu>,
    /// Active snippet tabstop navigation (`$1` → `$2` → `$0`) after accepting a multi-stop snippet.
    pub(crate) snippet: Option<crate::model::completion::SnippetSession>,
    pub(crate) hover: crate::hover::HoverState,
    /// Read-only: the HEAD side of a diff — selectable and copyable, not editable.
    pub(crate) read_only: bool,
    /// A commit message field: no gutter and no current line; the placeholder shows while it is
    /// empty. `None` — a regular editor.
    pub(crate) message: Option<SharedString>,
    /// Git: the HEAD version of the document and the changed blocks against it (gutter markers).
    pub(crate) git: crate::git_gutter::GitState,
    /// What can be run in the file: buttons in the gutter. `None` — nothing ever can.
    pub(in crate::ui) gutter_marks: Option<Vec<crate::api::GutterMark>>,
    /// Breakpoints and where the program being debugged stands.
    pub(in crate::ui) debug: crate::ui::breakpoints::DebugMarks,
    /// The window's plugins, once they know of the document: the context menu shows their items
    /// (part 8.2).
    pub(crate) plugins: Option<editor_menu::PluginMenu>,
    /// Annotations (blame) in the gutter and the gutter's menu.
    pub(crate) blame: crate::blame::BlameState,
    /// The context menu over the text (the right button, ⇧F10).
    pub(crate) menu: editor_menu::MenuState,
    /// What a host view draws over this editor for one frame (the diff viewer: changed blocks and
    /// words): the host sets it before every render, the element takes it. An editor shown in its
    /// own tab gets none.
    pub(crate) frame_decorations: Option<std::rc::Rc<crate::diff_view::Decorations>>,
    /// The text changes since the host last took them (`Some` — a host tracks positions through
    /// edits: the merge tool keeps its blocks on the lines they moved to). `None` — nothing is kept.
    pub(crate) recorded_changes: Option<Vec<TextChange>>,
    /// When the file was last written as far as this editor knows (opened, saved, reloaded): a
    /// newer time on disk means someone else changed it.
    pub(crate) disk_mtime: Option<std::time::SystemTime>,
    /// A Markdown file's layout and preview (part 10.4), once the editor has shown it in its tab.
    pub(crate) markdown: Option<crate::markdown_preview::MarkdownState>,
    /// The display rows of the lines: soft wraps (part 10.5).
    pub(crate) wrap: crate::wrap::WrapMap,
    /// Soft wraps as this editor's own choice (⌃⌥W); `None` — as Settings → Editor say for the
    /// file.
    pub(crate) soft_wrap: Option<bool>,
    /// The scrollbar's own state: when the thumb last showed, a drag in progress (part 10.5).
    pub(crate) scrollbar: crate::scrollbar::ScrollbarState,
    /// What another program changed in the file (a reload), and when: tinted a moment, then the
    /// tint fades ([`motion::FADE`]). Gone with the next edit.
    ///
    /// [`motion::FADE`]: flux_base::motion::FADE
    pub(crate) reload_tint: Option<(std::ops::Range<usize>, Instant)>,
    /// ⌃⌥W: where the caret's row was on screen (pixels from the top of the view), to keep it there
    /// once the rows change; `None` — the line at the top stays instead.
    pub(crate) rewrap_caret: Option<f32>,
    /// When soft wraps were last turned on or off by hand: the rewrapped text fades in
    /// ([`motion::FADE`]).
    ///
    /// [`motion::FADE`]: flux_base::motion::FADE
    pub(crate) rewrapped: Option<Instant>,
    pub(in crate::ui::view) _subscriptions: Vec<Subscription>,
}

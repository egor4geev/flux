//! Hover: the type and documentation of the symbol under the mouse (after a pause) or at the cursor
//! (F1), with the diagnostics at that place on top. Under the problems, as in JetBrains' error
//! tooltip: "Fix with Claude" (a new session) and "More actions… ⌥↵" (the context actions there).
//! F2 / ⇧F2 show the problem they go to in the same popup, without the documentation.
//!
//! A mouse popup stays while the mouse is over its symbol or over the popup itself; when it leaves
//! both, the popup hides after a moment (time to cross the gap to the popup). An edit, a cursor
//! movement, the editor losing focus, or Esc hide any popup; F1 again hides the one it showed.
//!
//! With ⌘ held, the word under the mouse is drawn as a link (underline, pointing hand): ⌘-click
//! goes to its definition (`navigation::cmd_click`). A plugin's link (part 10.3, `TRACK-142`) comes
//! before the word: ⌘-click goes to its plugin, and the popup over it starts with the plugin's
//! tooltip ([`crate::plugin_links`]).

use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_core::Selection;
use flux_core::movement;
use flux_core::text::{CharClass, char_class, line_len, line_start};
use flux_lsp::lsp_types::request::HoverRequest;
use flux_lsp::lsp_types::{
    HoverContents, HoverParams, HoverProviderCapability, MarkedString, TextDocumentIdentifier,
    TextDocumentPositionParams,
};
use flux_syntax::language_for_path;
use gpui::{
    AnyElement, App, Context, Corner, CursorStyle, DispatchPhase, Div, KeyBinding, KeyContext,
    Modifiers, ModifiersChangedEvent, MouseMoveEvent, Pixels, Point, Task, Window, actions,
    anchored, canvas, deferred, div, point, prelude::*, px,
};

use crate::diagnostics::{Diagnostic, Severity};
use crate::editor::Editor;
use crate::i18n::tr;
use crate::icons::{IconName, icon};
use crate::markdown::{self, Block, CodeBlock};
use crate::motion;
use crate::plugin_links;
use crate::popup::{self, POPUP_GAP, Side, WINDOW_MARGIN};
use crate::theme::{self, Theme, UiColors};
use crate::ui;

/// How long the mouse rests over a symbol before the popup shows.
const HOVER_DELAY: Duration = Duration::from_millis(500);
/// After the mouse leaves the symbol: time to reach the popup.
const HIDE_DELAY: Duration = Duration::from_millis(300);
const MAX_WIDTH: f32 = 560.;
const MAX_HEIGHT: f32 = 360.;
/// The popup goes above its line if there is this much room there (or more than below).
const MIN_ROOM_ABOVE: f32 = 160.;
/// The popup's text starts this far right of its left edge (border + padding): the popup is
/// shifted left by it, so the text lines up with the symbol.
const TEXT_INSET: f32 = 13.;

actions!(editor, [ShowHover, OpenLinkAtCaret]);
actions!(hover, [HideHover]);

pub fn init(cx: &mut App) {
    crate::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("f1", ShowHover, Some("Editor")),
            KeyBinding::new("escape", HideHover, Some("Editor && showing_hover")),
        ],
    );
}

/// Hover state of an editor (`Editor::hover`).
#[derive(Default)]
pub struct HoverState {
    /// The mouse rests over a symbol: the popup shows when the timer fires.
    pending: Option<Pending>,
    popup: Option<Popup>,
    /// The character under the mouse, as of its last move over the text.
    mouse_over: Option<usize>,
    /// The mouse is over the popup.
    over_popup: bool,
    /// The mouse left the symbol: the popup hides after [`HIDE_DELAY`].
    hide_task: Option<Task<()>>,
    next_id: usize,
    /// ⌘ is held over this word: it is drawn as a link.
    link: Option<Range<usize>>,
    /// The plugin's link `link` is (part 10.3).
    plugin_link: Option<plugin_links::Link>,
    /// What the popup drawn last showed, while it shows the same.
    content: Option<Rc<Content>>,
    /// The popup closing, and moving to another place (F2 / ⇧F2).
    motion: crate::git_gutter::PopupMotion<Shown>,
}

struct Pending {
    range: Range<usize>,
    _task: Task<()>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trigger {
    Mouse,
    Keyboard,
}

struct Popup {
    id: usize,
    trigger: Trigger,
    /// The symbol: the popup is anchored at its start, the mouse may move within it.
    range: Range<usize>,
    /// The selection when shown: a cursor movement hides the popup.
    selection: Selection,
    diagnostics: Vec<Diagnostic>,
    blocks: Vec<Block>,
    /// The hover request in flight.
    request: Option<Task<()>>,
    /// The tooltip of the plugin's link at the symbol, first in the popup.
    link_blocks: Vec<Block>,
    /// The link's plugin hasn't answered yet.
    link_waiting: bool,
    /// When the documentation and the link's tooltip came, if the popup was showing something
    /// already: they fade in.
    blocks_since: Option<Instant>,
    link_since: Option<Instant>,
}

impl Popup {
    /// The popup shows something: what comes now is added to it.
    fn has_content(&self) -> bool {
        !self.blocks.is_empty() || !self.diagnostics.is_empty() || !self.link_blocks.is_empty()
    }
}

/// From `Editor::text_changed`: an edit hides everything and cancels the waiting.
pub fn text_changed(editor: &mut Editor) {
    let hover = &mut editor.hover;
    hover.pending = None;
    hover.popup = None;
    hover.hide_task = None;
    hover.link = None;
    hover.plugin_link = None;
    // Gone at once: what was typed is where it stood.
    hover.motion = Default::default();
}

/// From `Editor::on_mouse_move`: a pause over a symbol shows its popup; leaving the symbol of the
/// shown popup hides it after a moment.
pub fn mouse_moved(editor: &mut Editor, event: &MouseMoveEvent, cx: &mut Context<Editor>) {
    // Dragging a selection: no hover.
    let position = match event.pressed_button {
        Some(_) => None,
        None => position_under(editor, event.position),
    };
    editor.hover.mouse_over = position;
    update_link(editor, event.modifiers, cx);
    if let Some(popup) = &editor.hover.popup
        && popup.trigger == Trigger::Mouse
    {
        if position.is_some_and(|p| popup.range.contains(&p)) {
            editor.hover.hide_task = None;
            editor.hover.pending = None;
            return;
        }
        schedule_hide(editor, cx);
    }
    let Some((position, range)) = position.and_then(|p| Some((p, hover_range(editor, p)?))) else {
        editor.hover.pending = None;
        return;
    };
    if editor
        .hover
        .pending
        .as_ref()
        .is_some_and(|pending| pending.range == range)
    {
        return;
    }
    let task = cx.spawn({
        let range = range.clone();
        async move |this, cx| {
            cx.background_executor().timer(HOVER_DELAY).await;
            this.update(cx, |editor, cx| {
                editor.hover.pending = None;
                show(editor, position, range, Trigger::Mouse, cx);
            })
            .ok();
        }
    });
    editor.hover.pending = Some(Pending { range, _task: task });
}

/// Adds `showing_hover` to the editor's key context while a popup is shown (Esc hides it).
pub fn extend_key_context(editor: &Editor, window: &Window, context: &mut KeyContext) {
    if is_visible(editor, window) {
        context.add("showing_hover");
    }
}

/// Registers the editor actions: F1 always, hiding only while there is a popup. Also follows ⌘
/// for the link under the mouse.
pub fn actions(root: Div, editor: &Editor, cx: &mut Context<Editor>) -> Div {
    root.on_modifiers_changed(cx.listener(|editor, event: &ModifiersChangedEvent, _, cx| {
        update_link(editor, event.modifiers, cx)
    }))
    .on_action(cx.listener(|editor, _: &ShowHover, _, cx| show_at_cursor(editor, cx)))
    .on_action(
        cx.listener(|editor, _: &OpenLinkAtCaret, window, cx| {
            open_link_at_caret(editor, window, cx)
        }),
    )
    .when(editor.hover.popup.is_some(), |root| {
        root.on_action(cx.listener(|editor, _: &HideHover, _, cx| {
            if editor.hover.popup.take().is_some() {
                cx.notify();
            } else {
                cx.propagate();
            }
        }))
    })
}

/// F1: the popup for the symbol at the cursor (at the end of a word — for that word); F1 again
/// hides it.
fn show_at_cursor(editor: &mut Editor, cx: &mut Context<Editor>) {
    let text = editor.document.text();
    let len = text.len_chars();
    let head = editor.document.selection().primary().head;
    let is_word = |pos: usize| pos < len && char_class(text.char(pos)) == CharClass::Word;
    let position = if !is_word(head) && head > 0 && is_word(head - 1) {
        head - 1
    } else {
        head
    };
    if let Some(popup) = &editor.hover.popup
        && popup.trigger == Trigger::Keyboard
        && popup.selection == *editor.document.selection()
    {
        editor.hover.popup = None;
        cx.notify();
        return;
    }
    // A plugin's link is the symbol whole (`TRACK-142`, not `142`).
    let range = if let Some((range, _)) = plugin_link_at(editor, position) {
        range
    } else if is_word(position) {
        let word = movement::word_range_at(text, position);
        word.from()..word.to()
    } else {
        position..(position + 1).min(len)
    };
    show(editor, position, range, Trigger::Keyboard, cx);
}

/// F2 / ⇧F2 went to the problem at `position`: its popup at the caret — the problem only, with its
/// actions; hidden by Esc, typing and caret moves.
pub fn show_problem(editor: &mut Editor, position: usize, cx: &mut Context<Editor>) {
    let diagnostics: Vec<Diagnostic> = editor
        .diagnostics
        .at(position)
        .into_iter()
        .cloned()
        .collect();
    let Some(first) = diagnostics.first() else {
        return;
    };
    let len = editor.document.text().len_chars();
    let range = if first.range.is_empty() {
        position..(position + 1).min(len.max(position + 1))
    } else {
        first.range.clone()
    };
    let id = editor.hover.next_id;
    editor.hover.next_id += 1;
    editor.hover.pending = None;
    editor.hover.hide_task = None;
    editor.hover.over_popup = false;
    editor.hover.popup = Some(Popup {
        id,
        trigger: Trigger::Keyboard,
        range,
        selection: editor.document.selection().clone(),
        diagnostics,
        blocks: Vec::new(),
        request: None,
        link_blocks: Vec::new(),
        link_waiting: false,
        blocks_since: None,
        link_since: None,
    });
    cx.notify();
}

/// Shows the popup for `position`: the diagnostics there right away, the server's hover when it
/// answers. Nothing to show — nothing shown (F1 says so in the status bar).
fn show(
    editor: &mut Editor,
    position: usize,
    range: Range<usize>,
    trigger: Trigger,
    cx: &mut Context<Editor>,
) {
    let diagnostics: Vec<Diagnostic> = editor
        .diagnostics
        .at(position)
        .into_iter()
        .cloned()
        .collect();
    let id = editor.hover.next_id;
    editor.hover.next_id += 1;
    let request = request(editor, position, id, cx);
    let link_waiting = request_link_tooltip(editor, position, id, cx);
    if request.is_none() && diagnostics.is_empty() && !link_waiting {
        editor.hover.popup = None;
        if trigger == Trigger::Keyboard {
            editor.show_status(tr("No documentation").into(), cx);
        }
        return;
    }
    let hover = &mut editor.hover;
    hover.popup = Some(Popup {
        id,
        trigger,
        range,
        selection: editor.document.selection().clone(),
        diagnostics,
        blocks: Vec::new(),
        request,
        link_blocks: Vec::new(),
        link_waiting,
        blocks_since: None,
        link_since: None,
    });
    hover.hide_task = None;
    hover.over_popup = false;
    cx.notify();
}

/// `textDocument/hover` at `position` of the document's servers that provide it — the main one and
/// the helpers (plugin API 0.4 `secondary`), whose contents follow the main server's under a rule;
/// what has come within [`crate::lsp::MERGE_DEADLINE`] shows, a later answer joins it. The answer
/// is prepared (Markdown parsed, code highlighted) in the background.
fn request(
    editor: &Editor,
    position: usize,
    id: usize,
    cx: &mut Context<Editor>,
) -> Option<Task<()>> {
    let servers =
        crate::lsp::merged_servers(editor, |capabilities| match &capabilities.hover_provider {
            Some(HoverProviderCapability::Simple(supported)) => *supported,
            Some(HoverProviderCapability::Options(_)) => true,
            None => false,
        });
    if servers.is_empty() {
        return None;
    }
    let text = editor.document.text().clone();
    let at = flux_lsp::position::to_lsp(&text, position);
    let responses: Vec<_> = servers
        .into_iter()
        .enumerate()
        .map(|(index, (server, uri))| {
            let params = HoverParams {
                text_document_position_params: TextDocumentPositionParams {
                    text_document: TextDocumentIdentifier { uri },
                    position: at,
                },
                work_done_progress_params: Default::default(),
            };
            let response = server.request::<HoverRequest>(params);
            async move { (index, response.await.ok().flatten()) }
        })
        .collect();
    let language = editor.document.path().and_then(language_for_path);
    let scopes = markdown::scopes(cx);
    Some(cx.spawn(async move |this, cx| {
        use futures::{FutureExt, StreamExt};
        let mut pending: futures::stream::FuturesUnordered<_> = responses.into_iter().collect();
        let mut deadline = cx
            .background_executor()
            .timer(crate::lsp::MERGE_DEADLINE)
            .fuse();
        let mut answers = Vec::new();
        // Until the deadline the answers wait for each other; after it each shows at once.
        let mut waiting = true;
        let mut fresh = false;
        loop {
            futures::select_biased! {
                answer = pending.next() => match answer {
                    Some(answer) => {
                        answers.push(answer);
                        fresh = true;
                    }
                    None => break,
                },
                _ = deadline => waiting = false,
            }
            if !waiting && fresh && !pending.is_empty() {
                fresh = false;
                let (blocks, range) =
                    prepare(&answers, &text, language.clone(), scopes.clone(), cx).await;
                let shown = this.update(cx, |editor, cx| {
                    received(editor, id, blocks, range, false, cx)
                });
                if shown.is_err() {
                    return;
                }
            }
        }
        let (blocks, range) = prepare(&answers, &text, language, scopes, cx).await;
        this.update(cx, |editor, cx| {
            received(editor, id, blocks, range, true, cx)
        })
        .ok();
    }))
}

/// The servers' hovers so far, joined in their order ([`flux_lsp::merge::hovers`]): blocks and the
/// range of the symbol.
async fn prepare(
    answers: &[(usize, Option<flux_lsp::lsp_types::Hover>)],
    text: &flux_core::Rope,
    language: Option<std::sync::Arc<flux_syntax::Language>>,
    scopes: Vec<String>,
    cx: &mut gpui::AsyncApp,
) -> (Vec<Block>, Option<Range<usize>>) {
    let mut ordered: Vec<_> = answers.to_vec();
    ordered.sort_by_key(|(index, _)| *index);
    let hover =
        flux_lsp::merge::hovers(ordered.into_iter().filter_map(|(_, hover)| hover).collect());
    let range = hover
        .as_ref()
        .and_then(|hover| hover.range)
        .map(|range| flux_lsp::position::range_from_lsp(text, range));
    let blocks = match hover {
        Some(hover) => {
            cx.background_executor()
                .spawn(async move {
                    let mut blocks = hover_blocks(hover.contents);
                    markdown::highlight(&mut blocks, language, &scopes);
                    blocks
                })
                .await
        }
        None => Vec::new(),
    };
    (blocks, range)
}

/// The servers' hover for the popup `id` (`last` — all of it, nothing more will come).
fn received(
    editor: &mut Editor,
    id: usize,
    blocks: Vec<Block>,
    range: Option<Range<usize>>,
    last: bool,
    cx: &mut Context<Editor>,
) {
    let Some(popup) = editor.hover.popup.as_mut().filter(|popup| popup.id == id) else {
        return;
    };
    if last {
        popup.request = None;
    }
    if !blocks.is_empty() && popup.has_content() && motion::enabled() {
        popup.blocks_since = Some(Instant::now());
    }
    popup.blocks = blocks;
    // The server knows the symbol better than our word boundaries (`r#type`, `a::b`); a plugin's
    // link keeps its own.
    if let Some(range) = range.filter(|range| {
        !range.is_empty()
            && range.contains(&popup.range.start)
            && !popup.link_waiting
            && popup.link_blocks.is_empty()
    }) {
        popup.range = range;
    }
    if last
        && popup.blocks.is_empty()
        && popup.diagnostics.is_empty()
        && popup.link_blocks.is_empty()
        && !popup.link_waiting
    {
        let keyboard = popup.trigger == Trigger::Keyboard;
        editor.hover.popup = None;
        if keyboard {
            editor.show_status(tr("No documentation").into(), cx);
        }
    }
    cx.notify();
}

/// Asks the plugin of the link at `position` (one with tooltips) for its tooltip: it goes to the
/// popup `id` when it comes. True while it is awaited.
fn request_link_tooltip(
    editor: &Editor,
    position: usize,
    id: usize,
    cx: &mut Context<Editor>,
) -> bool {
    let Some((_, link)) = plugin_link_at(editor, position) else {
        return false;
    };
    let store = editor.plugins.as_ref().map(|store| store.entity_id());
    let entity = cx.entity().downgrade();
    plugin_links::request_tooltip(&link, store, cx, move |markdown, cx| {
        entity
            .update(cx, |editor, cx| link_received(editor, id, markdown, cx))
            .ok();
    })
}

/// The plugin's tooltip for the popup `id`'s link came (none — nothing, or not in time).
fn link_received(
    editor: &mut Editor,
    id: usize,
    markdown: Option<String>,
    cx: &mut Context<Editor>,
) {
    let Some(popup) = editor.hover.popup.as_mut().filter(|popup| popup.id == id) else {
        return;
    };
    popup.link_waiting = false;
    let shown = popup.has_content();
    popup.link_blocks = markdown
        .map(|text| markdown::parse(&text))
        .unwrap_or_default();
    if !popup.link_blocks.is_empty() && shown && motion::enabled() {
        popup.link_since = Some(Instant::now());
    }
    if popup.link_blocks.is_empty()
        && popup.blocks.is_empty()
        && popup.diagnostics.is_empty()
        && popup.request.is_none()
    {
        editor.hover.popup = None;
    }
    cx.notify();
}

fn hover_blocks(contents: HoverContents) -> Vec<Block> {
    let mut blocks = match contents {
        HoverContents::Scalar(marked) => marked_blocks(marked),
        HoverContents::Array(items) => {
            let mut blocks = Vec::new();
            for marked in items {
                blocks.push(Block::Rule);
                blocks.extend(marked_blocks(marked));
            }
            blocks
        }
        HoverContents::Markup(content) => markdown::markup(&content),
    };
    markdown::tidy(&mut blocks);
    blocks
}

fn marked_blocks(marked: MarkedString) -> Vec<Block> {
    match marked {
        MarkedString::String(text) => markdown::parse(&text),
        MarkedString::LanguageString(code) => vec![Block::Code(CodeBlock {
            language: Some(code.language.to_ascii_lowercase()),
            text: code.value.trim_end_matches('\n').to_string(),
            highlights: Vec::new(),
        })],
    }
}

/// The character under a point of the window: over the text of a row, not past its end.
fn position_under(editor: &Editor, point: Point<Pixels>) -> Option<usize> {
    editor
        .layout
        .as_ref()?
        .char_at_point(editor.document.text(), point)
}

/// What a pause of the mouse at `pos` is about: a plugin's link with a tooltip (all of it), else
/// the symbol there.
fn hover_range(editor: &Editor, pos: usize) -> Option<Range<usize>> {
    match plugin_link_at(editor, pos) {
        Some((range, link)) if link.tooltip => Some(range),
        _ => symbol_range(editor, pos),
    }
}

/// The plugins' link at character `pos` of the document (part 10.3): its characters, and the
/// link. A very long line (a minified file) isn't searched.
pub(crate) fn plugin_link_at(
    editor: &Editor,
    pos: usize,
) -> Option<(Range<usize>, plugin_links::Link)> {
    const MAX_LINE: usize = 2000;
    let text = editor.document.text();
    if pos >= text.len_chars() {
        return None;
    }
    let line = text.char_to_line(pos);
    let start = line_start(text, line);
    let len = line_len(text, line);
    if len > MAX_LINE {
        return None;
    }
    let line_text = text.slice(start..start + len).to_string();
    let byte = line_text
        .char_indices()
        .nth(pos - start)
        .map_or(line_text.len(), |(byte, _)| byte);
    let store = editor.plugins.as_ref().map(|store| store.entity_id());
    let link = plugin_links::find(store, &line_text)
        .into_iter()
        .find(|link| link.range.contains(&byte))?;
    let from = start + line_text[..link.range.start].chars().count();
    let to = from + link.text.chars().count();
    Some((from..to, link))
}

/// The plugin's link at the caret goes to its plugin, as ⌘-click does (the keyboard's way, and the
/// scenarios').
fn open_link_at_caret(editor: &mut Editor, window: &mut Window, cx: &mut Context<Editor>) {
    let head = editor.document.selection().primary().head;
    let found = plugin_link_at(editor, head).or_else(|| {
        // Right after a link's last character still counts as on it.
        head.checked_sub(1)
            .and_then(|before| plugin_link_at(editor, before))
            .filter(|(range, _)| range.end == head)
    });
    match found {
        Some((_, link)) => {
            let store = editor
                .plugins
                .as_ref()
                .map(|store| store.entity_id())
                .or_else(|| plugin_links::store_of(window, cx));
            plugin_links::activate(&link, store, cx);
        }
        None => cx.propagate(),
    }
}

/// The symbol at `pos`: its word, or the character itself if a diagnostic is there.
fn symbol_range(editor: &Editor, pos: usize) -> Option<Range<usize>> {
    word_at(editor, pos)
        .or_else(|| (!editor.diagnostics.at(pos).is_empty()).then_some(pos..pos + 1))
}

fn word_at(editor: &Editor, pos: usize) -> Option<Range<usize>> {
    let text = editor.document.text();
    (char_class(text.char(pos)) == CharClass::Word).then(|| {
        let word = movement::word_range_at(text, pos);
        word.from()..word.to()
    })
}

/// ⌘ alone (as for ⌘-click) over a plugin's link, or over a word of a document with a language
/// server: that is the link.
fn update_link(editor: &mut Editor, modifiers: Modifiers, cx: &mut Context<Editor>) {
    let command = crate::keymap::secondary_alone(crate::keymap::KeyOs::current(), &modifiers);
    let mut plugin_link = None;
    let link = editor.hover.mouse_over.filter(|_| command).and_then(|pos| {
        match plugin_link_at(editor, pos) {
            Some((range, link)) => {
                plugin_link = Some(link);
                Some(range)
            }
            None => crate::lsp::document_server(editor).and_then(|_| word_at(editor, pos)),
        }
    });
    if link != editor.hover.link || plugin_link != editor.hover.plugin_link {
        editor.hover.link = link;
        editor.hover.plugin_link = plugin_link;
        cx.notify();
    }
}

/// The link under the mouse: an accent underline and the pointing hand over the word. Doesn't
/// take the mouse: the click goes to the editor (⌘-click).
fn render_link(editor: &Editor, window: &Window, cx: &App) -> Option<AnyElement> {
    let link = editor.hover.link.as_ref()?;
    if !window.modifiers().secondary() {
        return None;
    }
    let start = popup::anchor(editor, link.start)?;
    let end = popup::anchor(editor, link.end)?;
    if start.line_top != end.line_top {
        return None;
    }
    let ui = Theme::ui(cx);
    Some(
        anchored()
            .position(point(start.x, start.line_top))
            .child(
                div()
                    .w(end.x - start.x)
                    .h(start.line_bottom - start.line_top)
                    .border_b_1()
                    .border_color(ui.accent_text)
                    .cursor(CursorStyle::PointingHand),
            )
            .into_any_element(),
    )
}

fn schedule_hide(editor: &mut Editor, cx: &mut Context<Editor>) {
    if editor.hover.hide_task.is_some() {
        return;
    }
    editor.hover.hide_task = Some(cx.spawn(async move |this, cx| {
        cx.background_executor().timer(HIDE_DELAY).await;
        this.update(cx, |editor, cx| {
            let hover = &mut editor.hover;
            hover.hide_task = None;
            let Some(popup) = &hover.popup else {
                return;
            };
            let stays = hover.over_popup
                || hover
                    .mouse_over
                    .is_some_and(|position| popup.range.contains(&position));
            if popup.trigger == Trigger::Mouse && !stays {
                hover.popup = None;
                cx.notify();
            }
        })
        .ok();
    }));
}

/// From the popup's mouse watcher: where the mouse is relative to the popup and the text.
fn watch_mouse(editor: &mut Editor, over_popup: bool, over_text: bool, cx: &mut Context<Editor>) {
    let hover = &mut editor.hover;
    hover.over_popup = over_popup;
    if over_text || over_popup {
        return;
    }
    // Out of the editor (another panel, the title bar): no symbol under the mouse anymore.
    hover.mouse_over = None;
    if hover
        .popup
        .as_ref()
        .is_some_and(|popup| popup.trigger == Trigger::Mouse)
    {
        schedule_hide(editor, cx);
    }
}

fn is_visible(editor: &Editor, window: &Window) -> bool {
    let Some(popup) = &editor.hover.popup else {
        return false;
    };
    (!popup.blocks.is_empty() || !popup.diagnostics.is_empty() || !popup.link_blocks.is_empty())
        && popup.selection == *editor.document.selection()
        && editor.focus_handle.is_focused(window)
        && popup::anchor(editor, popup.range.start).is_some()
}

/// The link under the mouse, and the popup above the symbol's line (below it when there is no
/// room above).
pub fn render(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Vec<AnyElement> {
    let link = render_link(editor, window, cx);
    link.into_iter()
        .chain(render_popup(editor, window, cx))
        .collect()
}

/// What a popup shows, kept for its exit: drawn again from it while it fades out.
struct Content {
    /// The popup's id, and how many blocks of each kind it had: another — the content changed.
    key: (usize, usize, usize, usize),
    link_blocks: Vec<Block>,
    diagnostics: Vec<Diagnostic>,
    blocks: Vec<Block>,
    /// When the documentation and the link's tooltip came into a popup already showing something:
    /// they fade in ([`motion::FADE`]).
    blocks_since: Option<Instant>,
    link_since: Option<Instant>,
}

/// The popup as drawn: its content and its place.
#[derive(Clone)]
struct Shown {
    content: Rc<Content>,
    corner: Corner,
    position: Point<Pixels>,
    max_height: Pixels,
}

/// The popup to draw this frame, if it is visible, and its y in the document (the scroll added).
fn shown_popup(editor: &mut Editor, window: &Window) -> Option<(Shown, f32)> {
    if !is_visible(editor, window) {
        return None;
    }
    let popup = editor.hover.popup.as_ref()?;
    let anchor = popup::anchor(editor, popup.range.start)?;
    if editor.autoscroll.is_some() {
        window.request_animation_frame();
    }
    let (above, below) = popup::space(&anchor, window.viewport_size().height);
    let side = if above >= px(MIN_ROOM_ABOVE) || above > below {
        Side::Above
    } else {
        Side::Below
    };
    let room = match side {
        Side::Above => above,
        Side::Below => below,
    };
    let x = anchor.x - px(TEXT_INSET);
    let (corner, y) = match side {
        Side::Below => (Corner::TopLeft, anchor.line_bottom + px(POPUP_GAP)),
        Side::Above => (Corner::BottomLeft, anchor.line_top - px(POPUP_GAP)),
    };
    let key = (
        popup.id,
        popup.link_blocks.len(),
        popup.diagnostics.len(),
        popup.blocks.len(),
    );
    let content = match &editor.hover.content {
        Some(content) if content.key == key => content.clone(),
        _ => Rc::new(Content {
            key,
            link_blocks: popup.link_blocks.clone(),
            diagnostics: popup.diagnostics.clone(),
            blocks: popup.blocks.clone(),
            blocks_since: popup.blocks_since,
            link_since: popup.link_since,
        }),
    };
    editor.hover.content = Some(content.clone());
    let document_y = f32::from(anchor.line_top) + editor.scroll.y;
    let shown = Shown {
        content,
        corner,
        position: point(x, y),
        max_height: room.min(px(MAX_HEIGHT)),
    };
    Some((shown, document_y))
}

/// The popup, and the one that closed fading out. It grows out of its symbol: from its bottom left
/// corner above the line, its top left below; the server's answer filling it later keeps the same
/// popup — the new part fades in as the popup's height glides to it. F2 / ⇧F2 glide it to the next
/// problem, its content crossfading. Closed, it fades out (an edit hides it at once).
fn render_popup(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Vec<AnyElement> {
    let open = shown_popup(editor, window);
    if open.is_none() {
        editor.hover.content = None;
    }
    let leaving = editor.hover.motion.frame(
        open.as_ref().map(|(shown, y)| (shown, *y)),
        |a, b| a.content.key.0 == b.content.key.0,
        window,
    );
    let mut elements = Vec::new();
    if let Some((shown, progress)) = leaving {
        let panel = panel(editor, &shown, None, window, cx);
        let panel = motion::inert(motion::leaving_from(panel, progress, shown.position));
        // Its own ids: the next popup may be open beside it.
        elements.push(overlay(
            shown.corner,
            shown.position,
            div().id("hover-leaving").child(panel),
        ));
    }
    if let Some((shown, _)) = open {
        let fade = editor.hover.motion.content(window);
        let offset = editor.hover.motion.offset(window);
        let position = point(shown.position.x, shown.position.y + px(offset));
        let panel = panel(editor, &shown, Some(fade), window, cx);
        let panel = motion::Appear::pop((0., 0.)).apply_from("hover-pop", position, panel);
        elements.push(overlay(shown.corner, position, panel));
    }
    elements
}

/// A popup over the window at `position`, kept inside it.
fn overlay(corner: Corner, position: Point<Pixels>, panel: impl IntoElement) -> AnyElement {
    deferred(
        anchored()
            .anchor(corner)
            .position(position)
            .snap_to_window_with_margin(px(WINDOW_MARGIN))
            .child(panel),
    )
    .with_priority(1)
    .into_any_element()
}

/// The popup's panel. `fade`: how far its content has faded in (taking another popup's place);
/// `None` — a popup leaving, without the mouse watcher.
fn panel(
    editor: &Editor,
    shown: &Shown,
    fade: Option<f32>,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Div {
    let content = &shown.content;
    let id = content.key.0;
    let actions = problem_actions(editor, id, &content.diagnostics, cx);
    let theme = Theme::get(cx);
    let ui = theme.ui;
    // A part that came later fades in.
    let arriving = |since: Option<Instant>, element: AnyElement| match since {
        Some(since) if motion::running(since, motion::FADE) => div()
            .opacity(motion::animate(since, motion::FADE, window))
            .child(element)
            .into_any_element(),
        _ => element,
    };
    let link = (!content.link_blocks.is_empty()).then(|| {
        arriving(
            content.link_since,
            markdown::render(&content.link_blocks, ui.foreground, theme).into_any_element(),
        )
    });
    let blocks = (!content.blocks.is_empty()).then(|| {
        arriving(
            content.blocks_since,
            markdown::render(&content.blocks, ui.foreground, theme).into_any_element(),
        )
    });
    let body = div()
        .id(("hover", id))
        .max_w(px(MAX_WIDTH))
        .max_h(shown.max_height)
        .overflow_y_scroll()
        .p_3()
        .flex()
        .flex_col()
        .gap_2()
        .when_some(fade, |body, fade| body.opacity(fade))
        .when_some(link, |body, link| {
            body.child(link).when(
                !content.diagnostics.is_empty() || !content.blocks.is_empty(),
                |body| body.child(ui::divider(ui)),
            )
        })
        .children(content.diagnostics.iter().map(|d| diagnostic_row(d, ui)))
        .children(actions)
        .when(
            !content.diagnostics.is_empty() && !content.blocks.is_empty(),
            |body| body.child(ui::divider(ui)),
        )
        .children(blocks);
    let panel = popup::panel(ui)
        .occlude()
        .child(motion::glide_height("hover-height", body));
    if fade.is_none() {
        return panel;
    }
    // The mouse is watched over the whole window while the popup is shown: leaving the text and
    // the popup hides it, even if the mouse never moves over the text again.
    let editor_entity = cx.entity();
    let Some(text_bounds) = editor.layout.as_ref().map(|layout| layout.text_bounds) else {
        return panel;
    };
    let watcher = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                let over_popup = bounds.contains(&event.position);
                let over_text = text_bounds.contains(&event.position);
                editor_entity.update(cx, |editor, cx| {
                    watch_mouse(editor, over_popup, over_text, cx)
                });
            });
        },
    )
    .absolute()
    .inset_0();
    panel.child(watcher)
}

/// Under the problems: "Fix with Claude" (while Claude Code is on and the document is a file) and
/// "More actions… ⌥↵" — the context actions at the problem (the caret goes there first).
fn problem_actions(
    editor: &Editor,
    id: usize,
    diagnostics: &[Diagnostic],
    cx: &mut Context<Editor>,
) -> Option<AnyElement> {
    let problems: Vec<&Diagnostic> = diagnostics
        .iter()
        .filter(|d| d.severity != Severity::Hint)
        .collect();
    let first = problems.first()?;
    let ui = Theme::ui(cx);
    let link = |name: &'static str| {
        div()
            .id((name, id))
            .flex()
            .items_center()
            .gap_1()
            .px_1()
            .py_0p5()
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .text_color(ui.accent_text)
            .hover(move |style| style.bg(ui.hover))
    };
    let fix = editor
        .document
        .path()
        .map(|path| path.to_path_buf())
        .map(
            |path| match crate::agent_registry::default_enabled_factory(cx) {
                Some(factory) => {
                    let desc = factory.descriptor();
                    let glyph = crate::icons::agent_icon_name(&desc.icon);
                    let brand = crate::icons::agent_brand_color(desc.brand_color);
                    let label = crate::claude_actions::label_for(
                        crate::claude_actions::Ask::Fix,
                        &desc.name,
                    );
                    let action = crate::claude_actions::FixProblemsWithClaude {
                        path,
                        problems: problems
                            .iter()
                            .map(|d| crate::claude_actions::Problem::of(d, editor))
                            .collect(),
                    };
                    link("hover-fix-with-claude")
                        .child(crate::icons::glyph(glyph, brand, 13.))
                        .child(label)
                        .on_click(move |_, window, cx| {
                            window.dispatch_action(Box::new(action.clone()), cx)
                        })
                }
                None => link("hover-fix-with-claude")
                    .child(icon(IconName::Agents, ui.text_muted).size(px(13.)))
                    .child(tr("Connect an agent…"))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(crate::claude::OpenSettings), cx)
                    }),
            },
        );
    let start = first.range.start;
    let more = link("hover-more-actions")
        .child(tr("More actions…"))
        .child(ui::keys("⌥↵", ui))
        .on_click(cx.listener(move |editor, _, window, cx| {
            editor.hover.popup = None;
            editor.select_range(start..start, cx);
            window.dispatch_action(Box::new(crate::code_actions::ShowContextActions), cx);
        }));
    Some(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .ml(px(-4.))
            .text_size(px(theme::TEXT_SM))
            .children(fix)
            .child(more)
            .into_any_element(),
    )
}

fn diagnostic_row(diagnostic: &Diagnostic, ui: UiColors) -> impl IntoElement {
    let name = match diagnostic.severity {
        Severity::Error => IconName::Error,
        Severity::Warning => IconName::Warning,
        Severity::Info | Severity::Hint => IconName::Info,
    };
    let color = diagnostic.severity.color(&ui).unwrap_or(ui.dim);
    let source = match (&diagnostic.source, &diagnostic.code) {
        (Some(source), Some(code)) => Some(format!("{source}({code})")),
        (Some(source), None) => Some(source.clone()),
        (None, Some(code)) => Some(code.clone()),
        (None, None) => None,
    };
    div()
        .flex()
        .items_start()
        .gap_2()
        .child(icon(name, color).size(px(14.)).mt(px(2.)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(diagnostic.message.clone())
                .children(source.map(|source| {
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(source)
                })),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::lsp_types::{LanguageString, MarkupContent, MarkupKind};

    #[test]
    fn hover_contents_of_every_shape_become_blocks() {
        let markup = HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value: "```rust\nfn len(&self) -> usize\n```\n\n---\n\nReturns the length.".into(),
        });
        let blocks = hover_blocks(markup);
        assert_eq!(blocks.len(), 3, "{blocks:#?}");
        assert!(matches!(&blocks[0], Block::Code(code) if code.text == "fn len(&self) -> usize"));
        assert_eq!(blocks[1], Block::Rule);

        // Old-style marked strings: a code block and Markdown, separated; no leading rule.
        let array = HoverContents::Array(vec![
            MarkedString::LanguageString(LanguageString {
                language: "Go".into(),
                value: "func Println(a ...any)\n".into(),
            }),
            MarkedString::String("Println formats.".into()),
        ]);
        let blocks = hover_blocks(array);
        assert_eq!(blocks.len(), 3, "{blocks:#?}");
        assert!(
            matches!(&blocks[0], Block::Code(code) if code.language.as_deref() == Some("go")
                && code.text == "func Println(a ...any)")
        );
        assert_eq!(blocks[1], Block::Rule);

        let plain = HoverContents::Markup(MarkupContent {
            kind: MarkupKind::PlainText,
            value: "x: *int".into(),
        });
        assert!(
            matches!(&hover_blocks(plain)[0], Block::Paragraph(spans) if spans[0].text == "x: *int")
        );
        let empty = HoverContents::Scalar(MarkedString::String("  \n".into()));
        assert!(hover_blocks(empty).is_empty());
    }
}

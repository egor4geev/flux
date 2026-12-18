//! Links under the mouse: their tooltips, opening them.

use std::ops::Range;
use std::time::Instant;

use flux_core::text::{line_len, line_start};
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, CursorStyle, Modifiers, Window, anchored, div, point};

use crate::base::theme::Theme;
use crate::base::{links, markdown, motion, popup};
use crate::editor::ui::hover::word_at;
use crate::editor::{Editor, lsp};

/// Asks the plugin of the link at `position` (one with tooltips) for its tooltip: it goes to the
/// popup `id` when it comes. True while it is awaited.
pub(in crate::editor::ui::hover) fn request_link_tooltip(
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
    links::request_tooltip(&link, store, cx, move |markdown, cx| {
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

/// The plugins' link at character `pos` of the document (part 10.3): its characters, and the
/// link. A very long line (a minified file) isn't searched.
pub(crate) fn plugin_link_at(editor: &Editor, pos: usize) -> Option<(Range<usize>, links::Link)> {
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
    let link = links::find(store, &line_text)
        .into_iter()
        .find(|link| link.range.contains(&byte))?;
    let from = start + line_text[..link.range.start].chars().count();
    let to = from + link.text.chars().count();
    Some((from..to, link))
}

/// The plugin's link at the caret goes to its plugin, as ⌘-click does (the keyboard's way, and the
/// scenarios').
pub(in crate::editor::ui::hover) fn open_link_at_caret(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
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
                .or_else(|| links::store_of(window, cx));
            links::activate(&link, store, cx);
        }
        None => cx.propagate(),
    }
}

/// ⌘ alone (as for ⌘-click) over a plugin's link, or over a word of a document with a language
/// server: that is the link.
pub(in crate::editor::ui::hover) fn update_link(
    editor: &mut Editor,
    modifiers: Modifiers,
    cx: &mut Context<Editor>,
) {
    let command =
        crate::base::keymap::secondary_alone(crate::base::keymap::KeyOs::current(), &modifiers);
    let mut plugin_link = None;
    let link = editor.hover.mouse_over.filter(|_| command).and_then(|pos| {
        match plugin_link_at(editor, pos) {
            Some((range, link)) => {
                plugin_link = Some(link);
                Some(range)
            }
            None => lsp::document_server(editor).and_then(|_| word_at(editor, pos)),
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
pub(in crate::editor::ui::hover) fn render_link(
    editor: &Editor,
    window: &Window,
    cx: &App,
) -> Option<AnyElement> {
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

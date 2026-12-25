//! Drawing the menu: its side, its rows, the selected item's documentation, the leaving menu.

use std::ops::Range;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Corner, Div, Pixels, UniformListScrollHandle, Window,
    anchored, deferred, div, point, px, uniform_list,
};

use crate::Editor;
use crate::model::completion::{Item, Mode};
use crate::ui::completion::{
    KIND_GAP, KIND_SIZE, Placement, Session, close, confirm, row, session, session_mut,
};
use crate::ui::popup::{CARD_PADDING, ROW_HEIGHT, ROW_PADDING, card, documentation};
use flux_base::components as ui;
use flux_base::motion::{self, Appear};
use flux_base::popup::{self, Anchor, POPUP_GAP, Side, WINDOW_MARGIN};
use flux_base::theme::{self, Theme, UiColors};

pub(in crate::ui::completion) const MAX_VISIBLE_ROWS: usize = 10;

const MENU_WIDTH: f32 = 430.;

/// The card around the rows: its padding and border.
const CHROME: f32 = CARD_PADDING * 2. + 2.;

/// The documentation takes at most this much, and isn't shown with less than that much room.
const DOCS_MAX_HEIGHT: f32 = 200.;

const DOCS_MIN_HEIGHT: f32 = 60.;

/// The menu keeps the side of its word it appeared on while that side has room for this many rows
/// (or all of them, if fewer); a scroll that leaves it less takes the side anew.
const KEPT_SIDE_ROWS: usize = 3;

// --- Drawing ---

/// The menu under (or above) the word, the selected item's documentation in it, or the menu that closed fading out; `None` while there is nothing to show.
pub fn render(
    editor: &Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Option<AnyElement> {
    let session = session(editor);
    let open = session.and_then(|session| render_open(editor, session, window, cx));
    if let Some(session) = session {
        session
            .placed
            .set(open.as_ref().map(|(_, placement)| *placement));
    }
    match open {
        Some((menu, _)) => Some(menu),
        None => render_leaving(editor, window, cx),
    }
}

/// The open session's menu, and where it is.
fn render_open(
    editor: &Editor,
    session: &Session,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Option<(AnyElement, Placement)> {
    let list = session.list.as_ref()?;
    if !editor.focus_handle.is_focused(window) {
        // The keyboard went elsewhere: the session ends, not to come back with it. (The blur
        // event isn't sent while the window is in the background.)
        cx.defer_in(window, |editor, _, cx| close(editor, cx));
        return None;
    }
    if session.matches.is_empty() {
        return None;
    }
    let anchor = crate::popup::anchor(editor, session.word_start)?;
    // The scroll is about to change: the menu follows in the next frame.
    if editor.autoscroll.is_some() {
        window.request_animation_frame();
    }
    let theme = Theme::get(cx);
    let viewport = window.viewport_size();

    let rows = session.matches.len().min(MAX_VISIBLE_ROWS);
    let appeared = session.appeared.get();
    let (side, room) = menu_side(
        &anchor,
        rows,
        appeared.map(|(_, side)| side),
        viewport.height,
    );
    let since = appeared.map_or_else(Instant::now, |(since, _)| since);
    session.appeared.set(Some((since, side)));
    let rows = rows.min((((room - px(CHROME)) / px(ROW_HEIGHT)).floor() as usize).max(1));
    // What the rows leave: the documentation never pushes them.
    let left = room - px(CHROME + ROW_HEIGHT * rows as f32);

    // The labels line up with the word.
    let label_offset = 1. + CARD_PADDING + ROW_PADDING + KIND_SIZE + KIND_GAP;
    let width = px(MENU_WIDTH).min(viewport.width - px(WINDOW_MARGIN * 2.));
    let x = (anchor.x - px(label_offset))
        .min(viewport.width - width - px(WINDOW_MARGIN))
        .max(px(WINDOW_MARGIN));
    let selected = session.matches.get(session.selected)?;
    let placement = Placement {
        side,
        position: match side {
            Side::Below => point(x, anchor.line_bottom + px(POPUP_GAP)),
            Side::Above => point(x, anchor.line_top - px(POPUP_GAP)),
        },
        width,
        rows,
        docs_height: (left >= px(DOCS_MIN_HEIGHT)).then(|| left.min(px(DOCS_MAX_HEIGHT))),
        anchor: match side {
            Side::Below => point(anchor.x, anchor.line_bottom),
            Side::Above => point(anchor.x, anchor.line_top),
        },
    };
    let docs = docs(&list.items[selected.item], selected.item, &placement, theme);

    let menu = menu_rows(
        "completions",
        session.matches.len(),
        &session.scroll,
        rows,
        cx.processor(|editor, range: Range<usize>, _, cx| {
            range
                .map(|index| render_row(editor, index, cx))
                .collect::<Vec<_>>()
        }),
    );
    let content = menu_card(menu, docs, &placement, theme.ui);
    // It pops out of its word once a session: the list narrowing as one types, or coming back
    // after a moment without matches, doesn't replay it.
    let content = if motion::running(since, motion::POP) {
        let origin_x = ((anchor.x - x) / width).clamp(0., 1.);
        let origin_y = match side {
            Side::Below => 0.,
            Side::Above => 1.,
        };
        Appear::pop((origin_x, origin_y))
            .style(content, motion::animate(since, motion::POP, window))
    } else {
        content
    };
    Some((place(&placement, content), placement))
}

/// The side of the word for a menu of `rows` rows, and the room there: the side it appeared on
/// (`kept`) while that still has room — typing doesn't flip it over the word as the list narrows —
/// else the one below if the menu fits there.
fn menu_side(
    anchor: &Anchor,
    rows: usize,
    kept: Option<Side>,
    window_height: Pixels,
) -> (Side, Pixels) {
    let height = |rows: usize| px(ROW_HEIGHT * rows as f32 + CHROME);
    if let Some(kept) = kept {
        let (above, below) = popup::space(anchor, window_height);
        let room = match kept {
            Side::Above => above,
            Side::Below => below,
        };
        if room >= height(rows.min(KEPT_SIDE_ROWS)) {
            return (kept, room);
        }
    }
    popup::side(
        anchor,
        height(rows),
        window_height,
        kept.unwrap_or(Side::Below),
    )
}

/// The rows, `rows` of them in view.
fn menu_rows<R: IntoElement>(
    id: &'static str,
    count: usize,
    scroll: &UniformListScrollHandle,
    rows: usize,
    render_rows: impl 'static + Fn(Range<usize>, &mut Window, &mut App) -> Vec<R>,
) -> AnyElement {
    uniform_list(id, count, render_rows)
        .track_scroll(scroll.clone())
        .flex_none()
        .h(px(ROW_HEIGHT * rows as f32))
        .into_any_element()
}

/// The rows and the documentation in one card, the rows by the word.
fn menu_card(
    menu: AnyElement,
    docs: Option<AnyElement>,
    placement: &Placement,
    ui: UiColors,
) -> Div {
    let line = docs.is_some().then(|| ui::divider(ui).flex_none());
    let card = card(ui).w(placement.width);
    match placement.side {
        Side::Below => card
            .child(menu)
            .children(line.map(|line| line.mt(px(CARD_PADDING))))
            .children(docs),
        Side::Above => card
            .children(docs)
            .children(line.map(|line| line.mb(px(CARD_PADDING))))
            .child(menu),
    }
}

/// `content` over the window at the placement's point, shifted inward near the window's edges.
pub(in crate::ui::completion) fn place(
    placement: &Placement,
    content: impl IntoElement,
) -> AnyElement {
    let corner = match placement.side {
        Side::Below => Corner::TopLeft,
        Side::Above => Corner::BottomLeft,
    };
    deferred(
        anchored()
            .anchor(corner)
            .position(placement.position)
            .snap_to_window_with_margin(px(WINDOW_MARGIN))
            .child(content),
    )
    .with_priority(2)
    .into_any_element()
}

/// The menu that closed, fading out and shrinking back into its word where it was drawn last; it
/// takes no input. Not once a newer menu has shown.
fn render_leaving(
    editor: &Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Option<AnyElement> {
    let menu = editor.completion.as_ref()?;
    if menu
        .session
        .as_ref()
        .is_some_and(|session| session.appeared.get().is_some())
    {
        return None;
    }
    let leaving = menu.leaving.as_ref().filter(|leaving| !leaving.done())?;
    let progress = leaving.progress(window);
    let ghost = &leaving.value;
    let placement = ghost.placement;
    let theme = Theme::get(cx);
    let docs = ghost
        .matches
        .get(ghost.selected)
        .and_then(|m| docs(&ghost.list.items[m.item], m.item, &placement, theme));
    let menu = menu_rows(
        "completions-leaving",
        ghost.matches.len(),
        &ghost.scroll,
        placement.rows,
        cx.processor(|editor, range: Range<usize>, _, cx| {
            range
                .map(|index| render_leaving_row(editor, index, cx))
                .collect::<Vec<_>>()
        }),
    );
    let content = menu_card(menu, docs, &placement, theme.ui);
    let content = motion::leaving_from(content, progress, placement.anchor);
    Some(place(&placement, motion::inert(content)))
}

fn render_row(editor: &mut Editor, index: usize, cx: &mut Context<Editor>) -> AnyElement {
    let ui = Theme::ui(cx);
    let Some((session, list)) = session(editor).and_then(|s| Some((s, s.list.as_ref()?))) else {
        return div().into_any_element();
    };
    let Some(m) = session.matches.get(index) else {
        return div().into_any_element();
    };
    let row = row(&list.items[m.item], m, index, index == session.selected, ui);
    row.on_click(cx.listener(move |editor, _: &ClickEvent, window, cx| {
        if let Some(session) = session_mut(editor) {
            session.selected = index;
        }
        confirm(editor, Mode::Insert, window, cx)
    }))
    .into_any_element()
}

/// A row of the menu fading out: as it was, without the click.
fn render_leaving_row(editor: &mut Editor, index: usize, cx: &mut Context<Editor>) -> AnyElement {
    let ui = Theme::ui(cx);
    let ghost = editor
        .completion
        .as_ref()
        .and_then(|menu| menu.leaving.as_ref())
        .map(|leaving| &leaving.value);
    let Some((ghost, m)) = ghost.and_then(|ghost| Some((ghost, ghost.matches.get(index)?))) else {
        return div().into_any_element();
    };
    let row = row(
        &ghost.list.items[m.item],
        m,
        index,
        index == ghost.selected,
        ui,
    );
    row.into_any_element()
}

/// The selected item's signature, documentation and origin, scrolling on their own; `None` if it
/// has none of them (yet) or there is no room.
fn docs(item: &Item, index: usize, placement: &Placement, theme: &Theme) -> Option<AnyElement> {
    let max_height = placement.docs_height?;
    let ui = theme.ui;
    let detail = item.signature();
    let origin = item.origin();
    // The signature is there at once, with its colors once the documentation is prepared.
    let blocks = item.docs.as_deref().filter(|blocks| !blocks.is_empty());
    if blocks.is_none() && detail.is_none() {
        return None;
    }
    Some(
        div()
            .id(("completion-docs", index))
            .flex_none()
            .max_h(max_height)
            .overflow_y_scroll()
            .px(px(9.))
            .pt(px(8.))
            .pb(px(5.))
            .flex()
            .flex_col()
            .gap(px(5.))
            .map(|docs| match blocks {
                Some(blocks) => docs.child(documentation(blocks, theme).flex_none()),
                None => docs.children(detail.map(|detail| {
                    div()
                        .flex_none()
                        .font_family(theme::code_font())
                        .text_size(px(12.5))
                        .child(detail.to_string())
                })),
            })
            .children(origin.map(|origin| {
                div()
                    .flex_none()
                    .text_size(px(11.5))
                    .text_color(ui.text_muted)
                    .child(origin.to_string())
            }))
            .into_any_element(),
    )
}

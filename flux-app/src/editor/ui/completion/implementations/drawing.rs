//! Drawing the menu: its side, its rows, the leaving one, the documentation panel.

use std::ops::Range;
use std::time::Instant;

use flux_lsp::lsp_types::CompletionItemKind;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Corner, Div, FontWeight, HighlightStyle, Hsla, Pixels,
    Stateful, StyledText, UniformListScrollHandle, Window, anchored, deferred, div, point, px,
    uniform_list,
};

use crate::base::components::{self as ui, RADIUS_SM, RADIUS_XS};
use crate::base::markdown;
use crate::base::motion::{self, Appear};
use crate::base::picker::byte_ranges;
use crate::base::popup::{self, Anchor, POPUP_GAP, Side, WINDOW_MARGIN};
use crate::base::theme::{self, Theme, UiColors};
use crate::editor::Editor;
use crate::editor::model::completion::{Item, Match, Mode};
use crate::editor::ui::completion::{Placement, Session, confirm, session, session_mut};

/// Height of a menu row.
const ROW_HEIGHT: f32 = 26.;

pub(in crate::editor::ui::completion) const MAX_VISIBLE_ROWS: usize = 10;

const MENU_WIDTH: f32 = 440.;

/// Inset of the rows from the menu edge, and of a row's content from the row edge.
const MENU_PADDING: f32 = 4.;

const ROW_PADDING: f32 = 6.;

/// The kind badge before the label, and the gap after it.
const KIND_SIZE: f32 = 16.;

const KIND_GAP: f32 = 8.;

/// The documentation of the selected item, beside the menu.
const DOCS_WIDTH: f32 = 360.;

const DOCS_MAX_HEIGHT: f32 = 320.;

/// The menu keeps the side of its word it appeared on while that side has room for this many rows
/// (or all of them, if fewer); a scroll that leaves it less takes the side anew.
const KEPT_SIDE_ROWS: usize = 3;

// --- Drawing ---

/// The menu under (or above) the word, with the selected item's documentation beside it, or the
/// menu that closed fading out; `None` while there is nothing to show.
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
    if session.matches.is_empty() || !editor.focus_handle.is_focused(window) {
        return None;
    }
    let anchor = crate::editor::popup::anchor(editor, session.word_start)?;
    // The scroll is about to change: the menu follows in the next frame.
    if editor.autoscroll.is_some() {
        window.request_animation_frame();
    }
    let theme = Theme::get(cx);
    let viewport = window.viewport_size();

    let chrome = MENU_PADDING * 2. + 2.;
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
    let rows = rows.min((((room - px(chrome)) / px(ROW_HEIGHT)).floor() as usize).max(1));

    // The labels line up with the word.
    let label_offset = 1. + MENU_PADDING + ROW_PADDING + KIND_SIZE + KIND_GAP;
    let x = (anchor.x - px(label_offset))
        .min(viewport.width - px(MENU_WIDTH + WINDOW_MARGIN))
        .max(px(WINDOW_MARGIN));
    let selected = session.matches.get(session.selected)?;
    let docs_height = room.min(px(DOCS_MAX_HEIGHT));
    let docs = docs_panel(
        &list.items[selected.item],
        selected.item,
        docs_height,
        theme,
    );
    let docs_width = px(DOCS_WIDTH + POPUP_GAP);
    let docs_right = x + px(MENU_WIDTH) + docs_width <= viewport.width - px(WINDOW_MARGIN);
    let docs_left = !docs_right && x - docs_width >= px(WINDOW_MARGIN);
    let docs = docs.filter(|_| docs_right || docs_left);
    let origin_x = if docs.is_some() && docs_left {
        x - docs_width
    } else {
        x
    };
    let placement = Placement {
        side,
        position: match side {
            Side::Below => point(origin_x, anchor.line_bottom + px(POPUP_GAP)),
            Side::Above => point(origin_x, anchor.line_top - px(POPUP_GAP)),
        },
        rows,
        docs_left: docs.is_some().then_some(docs_left),
        docs_height,
        anchor: match side {
            Side::Below => point(anchor.x, anchor.line_bottom),
            Side::Above => point(anchor.x, anchor.line_top),
        },
    };

    let menu = menu_panel(
        theme.ui,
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
    let content = arrange(menu, docs, &placement);
    // It pops out of its word once a session: the list narrowing as one types, or coming back
    // after a moment without matches, doesn't replay it.
    let content = if motion::running(since, motion::POP) {
        let width = match placement.docs_left {
            Some(_) => MENU_WIDTH + DOCS_WIDTH + POPUP_GAP,
            None => MENU_WIDTH,
        };
        let origin_x = ((anchor.x - origin_x) / px(width)).clamp(0., 1.);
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
    let chrome = MENU_PADDING * 2. + 2.;
    let height = |rows: usize| px(ROW_HEIGHT * rows as f32 + chrome);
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

/// The menu itself: its rows in a list `rows` high.
fn menu_panel<R: IntoElement>(
    ui: UiColors,
    id: &'static str,
    count: usize,
    scroll: &UniformListScrollHandle,
    rows: usize,
    render_rows: impl 'static + Fn(Range<usize>, &mut Window, &mut App) -> Vec<R>,
) -> Div {
    popup::panel(ui)
        .occlude()
        .w(px(MENU_WIDTH))
        .p(px(MENU_PADDING))
        .child(
            uniform_list(id, count, render_rows)
                .track_scroll(scroll.clone())
                .h(px(ROW_HEIGHT * rows as f32)),
        )
}

/// The menu and the documentation beside it, their edges by the word in line.
fn arrange(menu: Div, docs: Option<AnyElement>, placement: &Placement) -> Div {
    div()
        .flex()
        .gap(px(POPUP_GAP))
        .map(|row| match placement.side {
            Side::Below => row.items_start(),
            Side::Above => row.items_end(),
        })
        .map(|row| match (docs, placement.docs_left) {
            (Some(docs), Some(true)) => row.child(docs).child(menu),
            (Some(docs), Some(false)) => row.child(menu).child(docs),
            _ => row.child(menu),
        })
}

/// `content` over the window at the placement's point, shifted inward near the window's edges.
pub(in crate::editor::ui::completion) fn place(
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
    let docs = placement
        .docs_left
        .and_then(|_| ghost.matches.get(ghost.selected))
        .and_then(|m| {
            docs_panel(
                &ghost.list.items[m.item],
                m.item,
                placement.docs_height,
                theme,
            )
        });
    let menu = menu_panel(
        theme.ui,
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
    let content = arrange(menu, docs, &placement);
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
    div()
        .w_full()
        .h(px(ROW_HEIGHT))
        .child(
            row.on_click(cx.listener(move |editor, _: &ClickEvent, window, cx| {
                if let Some(session) = session_mut(editor) {
                    session.selected = index;
                }
                confirm(editor, Mode::Insert, window, cx)
            })),
        )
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
    div()
        .w_full()
        .h(px(ROW_HEIGHT))
        .child(row)
        .into_any_element()
}

/// A row: the kind's badge, the label with the matched characters, its detail and description.
pub(in crate::editor::ui::completion) fn row(
    item: &Item,
    m: &Match,
    index: usize,
    selected: bool,
    ui: UiColors,
) -> Stateful<Div> {
    let (letter, color) = kind_style(item.lsp.kind, ui);
    let deprecated = item.deprecated();
    let inline_detail = item
        .lsp
        .label_details
        .as_ref()
        .and_then(|d| d.detail.clone());
    let description = item.description();
    let label = label_text(&item.lsp.label, &m.positions, ui);
    div()
        .id(index)
        .size_full()
        .px(px(ROW_PADDING))
        .flex()
        .items_center()
        .gap(px(KIND_GAP))
        .overflow_hidden()
        .rounded(px(RADIUS_SM))
        .cursor_pointer()
        .when(selected, |row| row.bg(ui.list_selected))
        .when(!selected, |row| row.hover(|style| style.bg(ui.hover)))
        .child(kind_badge(letter, color))
        .child(
            div()
                .flex_none()
                .flex()
                .items_baseline()
                .whitespace_nowrap()
                .font_family(theme::code_font())
                .text_color(if deprecated { ui.dim } else { ui.foreground })
                .when(deprecated, |label| label.line_through())
                .child(label)
                .children(inline_detail.map(|detail| div().text_color(ui.dim).child(detail))),
        )
        // Right-aligned; a description too long is cut at its end, not at its start.
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .overflow_hidden()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .children(
                    description
                        .map(|text| div().ml_auto().flex_none().whitespace_nowrap().child(text)),
                ),
        )
}

/// The label with the matched characters highlighted.
fn label_text(label: &str, positions: &[usize], ui: UiColors) -> StyledText {
    let style = HighlightStyle {
        color: Some(ui.match_text),
        font_weight: Some(FontWeight::SEMIBOLD),
        ..Default::default()
    };
    StyledText::new(label.to_string()).with_highlights(
        byte_ranges(label, positions)
            .into_iter()
            .map(|r| (r, style)),
    )
}

/// The kind of an item as a letter on a tinted square: the hue groups kinds (functions violet,
/// types orange, values blue, keywords red).
fn kind_badge(letter: &'static str, color: Hsla) -> Div {
    div()
        .flex_none()
        .size(px(KIND_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_XS))
        .bg(UiColors::tint(color, 0.16))
        .font_family(theme::code_font())
        .text_size(px(theme::TEXT_XS))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(letter)
}

fn kind_style(kind: Option<CompletionItemKind>, ui: UiColors) -> (&'static str, Hsla) {
    use CompletionItemKind as Kind;
    match kind {
        Some(Kind::METHOD) => ("m", ui.violet),
        Some(Kind::FUNCTION) => ("f", ui.violet),
        Some(Kind::CONSTRUCTOR) => ("c", ui.violet),
        Some(Kind::FIELD) => ("f", ui.blue),
        Some(Kind::PROPERTY) => ("p", ui.blue),
        Some(Kind::VARIABLE) => ("v", ui.cyan),
        Some(Kind::VALUE) => ("v", ui.blue),
        Some(Kind::CONSTANT) => ("c", ui.blue),
        Some(Kind::ENUM_MEMBER) => ("e", ui.blue),
        Some(Kind::CLASS) => ("C", ui.orange),
        Some(Kind::STRUCT) => ("S", ui.orange),
        Some(Kind::ENUM) => ("E", ui.orange),
        Some(Kind::TYPE_PARAMETER) => ("T", ui.orange),
        Some(Kind::INTERFACE) => ("I", ui.teal),
        Some(Kind::MODULE) => ("M", ui.amber),
        Some(Kind::EVENT) => ("e", ui.amber),
        Some(Kind::KEYWORD) => ("k", ui.red),
        Some(Kind::OPERATOR) => ("o", ui.red),
        Some(Kind::SNIPPET) => ("s", ui.green),
        Some(Kind::COLOR) => ("c", ui.pink),
        Some(Kind::FOLDER) => ("D", ui.folder),
        Some(Kind::FILE | Kind::REFERENCE | Kind::UNIT) => ("r", ui.dim),
        _ => ("t", ui.dim),
    }
}

/// The selected item's signature and documentation; `None` if it has neither (yet).
fn docs_panel(item: &Item, index: usize, max_height: Pixels, theme: &Theme) -> Option<AnyElement> {
    let ui = theme.ui;
    let docs = item.docs.as_deref().filter(|blocks| !blocks.is_empty());
    // Above the documentation the signature helps even if the row has it; alone, only if the row
    // doesn't show it already.
    let detail = item
        .lsp
        .detail
        .as_deref()
        .filter(|detail| !detail.trim().is_empty())
        .filter(|detail| docs.is_some() || item.description().as_deref() != Some(*detail));
    if detail.is_none() && docs.is_none() {
        return None;
    }
    Some(
        popup::panel(ui)
            .occlude()
            .w(px(DOCS_WIDTH))
            .child(
                div()
                    .id(("completion-docs", index))
                    .max_h(max_height)
                    .overflow_y_scroll()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(detail.map(|detail| {
                        div()
                            .font_family(theme::code_font())
                            .text_color(ui.text_muted)
                            .child(detail.to_string())
                    }))
                    .when(detail.is_some() && docs.is_some(), |panel| {
                        panel.child(ui::divider(ui))
                    })
                    .children(docs.map(|blocks| markdown::render(blocks, ui.foreground, theme))),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_have_letters_and_colors() {
        let ui = Theme::flux_night().ui;
        assert_eq!(
            kind_style(Some(CompletionItemKind::METHOD), ui),
            ("m", ui.violet)
        );
        assert_eq!(
            kind_style(Some(CompletionItemKind::STRUCT), ui),
            ("S", ui.orange)
        );
        assert_eq!(kind_style(None, ui), ("t", ui.dim));
    }
}

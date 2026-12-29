use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{AnyElement, App, FontWeight, MouseButton, MouseUpEvent, SharedString, div, px};

use crate::actions::{AnnotateBoard, ToggleBoard};
use crate::api::BoardNetworkView;
use crate::model::implementations::geometry::freshness_at;
use crate::ui::panel::implementations::network_bar::render_network_button;
use crate::ui::panel::implementations::save_form::bookmark;
use crate::ui::panel::{BoardCommand, BoardCommandCallback, BoardRenderContext, BoardViewState};
use crate::{Board, Deck, Freshness, Placement};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion;

const HEADER_HEIGHT: f32 = 41.;
const MIN_TAB_WIDTH: f32 = 62.;
const MAX_MULTI_TAB_WIDTH: f32 = 192.;
const MAX_SINGLE_TAB_WIDTH: f32 = 280.;

/// Renders the 41 pt board header: closable page tabs, freshness label, network button, and controls.
pub(in crate::ui::panel) fn render_header(
    deck: &Deck,
    state: &BoardViewState,
    board_width: f32,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
    cx: &App,
) -> AnyElement {
    if let Some(form) = &state.preview_form {
        return with_corner(form.render(ctx, on_cmd), ctx, on_cmd, cx);
    }
    if let Some(form) = &state.save_form {
        return with_corner(form.render(board_width - 36., ctx, on_cmd), ctx, on_cmd, cx);
    }
    if state.is_annotating() {
        return with_corner(render_annotation_bar(ctx, on_cmd), ctx, on_cmd, cx);
    }
    let ui = ctx.ui;
    let show_freshness = board_width >= 640.;
    let freshness = show_freshness
        .then(|| render_freshness(deck, ctx))
        .flatten();
    let controls_estimate = estimated_controls_width(deck, state, board_width, ctx)
        + if freshness.is_some() { 116. } else { 0. };
    let tabs = render_tabs(deck, state, board_width - controls_estimate, ctx, on_cmd);
    let controls = render_controls(deck, board_width, state, ctx, on_cmd, cx);
    div()
        .h(px(HEADER_HEIGHT))
        .flex_none()
        .w_full()
        .min_w_0()
        .pl(px(8.))
        .pr(px(6.))
        .flex()
        .items_center()
        .gap(px(4.))
        .border_b_1()
        .border_color(ui.divider)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .flex()
                .items_center()
                .child(tabs),
        )
        .children(freshness)
        .child(controls)
        .into_any_element()
}

fn estimated_controls_width(
    deck: &Deck,
    state: &BoardViewState,
    board_width: f32,
    ctx: &BoardRenderContext,
) -> f32 {
    // Header padding, panel borders, more, divider, collapse, and inter-item gaps.
    let mut width = 18. + 2. + 28. + 9. + 28. + 6.;
    let full = deck.placement() == Placement::Full;
    if !full || ctx.chat_width >= crate::WIDE_CHAT_THRESHOLD {
        width += 30.;
    }
    if let Some(board) = deck.current() {
        width += 30.; // bookmark or reload + gap
        width += if board_width >= 560. { 96. } else { 28. }; // annotate + gap
        if board.document().preview().is_none() {
            let pending = state.network().has_pending_for(board.id());
            width += if pending && board_width >= 520. {
                82.
            } else {
                30.
            };
        }
    }
    width
}

/// Computes a per-tab maximum width so multiple tabs fit simultaneously when room allows while
/// never crushing the close button below a readable tab width on narrow panels.
pub(crate) fn compute_tab_max_width(available_width: f32, count: usize) -> f32 {
    if count <= 1 {
        return available_width.clamp(MIN_TAB_WIDTH, MAX_SINGLE_TAB_WIDTH);
    }
    let gaps = (count.saturating_sub(1) as f32) * 3.;
    let share = (available_width - gaps) / (count as f32);
    share.clamp(MIN_TAB_WIDTH, MAX_MULTI_TAB_WIDTH)
}

fn render_annotation_bar(ctx: &BoardRenderContext, on_cmd: &BoardCommandCallback) -> AnyElement {
    let ui = ctx.ui;
    let on_cancel = on_cmd.clone();
    let on_done = on_cmd.clone();
    div()
        .h(px(HEADER_HEIGHT))
        .flex_none()
        .w_full()
        .min_w_0()
        .pl(px(12.))
        .pr(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .border_b_1()
        .border_color(ui.divider)
        .child(
            icon(IconName::Pencil, ui.accent_text)
                .size(px(14.))
                .flex_none(),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.accent_text)
                .child(tr("Click what needs to change")),
        )
        .child(
            div()
                .id(SharedString::from(format!(
                    "{}-board-annotate-cancel",
                    ctx.scope
                )))
                .flex_none()
                .h(px(26.))
                .px(px(10.))
                .rounded(px(7.))
                .bg(ui.elevated)
                .border_1()
                .border_color(ui.divider)
                .flex()
                .items_center()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.foreground)
                .cursor_pointer()
                .hover(move |s| s.bg(ui.hover))
                .active(motion::press)
                .tooltip(ui::tooltip(tr("Cancel"), Some("Esc".into())))
                .on_click(move |_, window, cx| on_cancel(BoardCommand::CancelAnnotate, window, cx))
                .child(tr("Cancel")),
        )
        .child(
            div()
                .id(SharedString::from(format!(
                    "{}-board-annotate-done",
                    ctx.scope
                )))
                .flex_none()
                .h(px(26.))
                .px(px(11.))
                .rounded(px(7.))
                .bg(ui.accent)
                .flex()
                .items_center()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.accent_label())
                .cursor_pointer()
                .hover(|s| s.opacity(0.92))
                .active(motion::press)
                .on_click(move |_, window, cx| on_done(BoardCommand::ToggleAnnotate, window, cx))
                .child(tr("Done")),
        )
        .into_any_element()
}

fn render_tabs(
    deck: &Deck,
    state: &BoardViewState,
    available_width: f32,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
) -> AnyElement {
    let ui = ctx.ui;
    if !deck.has_boards() {
        return div()
            .h(px(27.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(7.))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ui.foreground)
            .child(icon(IconName::Easel, ui.text_muted).size(px(14.)))
            .child(tr("Board"))
            .into_any_element();
    }
    let count = deck.boards().len();
    let many = count > 1;
    let tab_max_w = compute_tab_max_width(available_width, count);
    let current_id = deck.current().map(|b| b.id());
    div()
        .id(SharedString::from(format!("{}-board-tabs", ctx.scope)))
        .flex_1()
        .min_w_0()
        .overflow_x_scroll()
        .track_scroll(&state.tabs_scroll)
        .flex()
        .items_center()
        .gap(px(3.))
        .children(deck.boards().iter().enumerate().map(|(idx, board)| {
            render_tab(
                idx,
                board,
                current_id == Some(board.id()),
                many,
                tab_max_w,
                state,
                ctx,
                on_cmd,
            )
        }))
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_tab(
    idx: usize,
    board: &Board,
    active: bool,
    many: bool,
    max_width: f32,
    state: &BoardViewState,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
) -> AnyElement {
    let ui = ctx.ui;
    let board_id = board.id().to_string();
    let select_id = board_id.clone();
    let middle_id = board_id.clone();
    let close_id = board_id;
    let title = SharedString::from(state.display_title(board).to_string());
    let tooltip_title = title.clone();
    let unread = board.has_unread() && !active;
    let preview = board.document().preview().is_some();
    let show_icon = preview || !many || max_width >= 118.;
    let glyph = if preview {
        IconName::Globe
    } else {
        IconName::Easel
    };
    let on_select = on_cmd.clone();
    let on_middle = on_cmd.clone();
    let tab_id = SharedString::from(format!("{}-board-tab-{idx}", ctx.scope));
    let close_btn = tab_close_button(idx, close_id, active, ctx, on_cmd);

    div()
        .id(tab_id)
        .flex_none()
        .h(px(27.))
        .pl(px(if show_icon { 7. } else { 6. }))
        .pr(px(2.))
        .min_w(px(MIN_TAB_WIDTH.min(max_width)))
        .max_w(px(max_width))
        .rounded(px(7.))
        .flex()
        .items_center()
        .gap(px(3.))
        .text_size(px(12.5))
        .cursor_pointer()
        .text_color(if active { ui.foreground } else { ui.text_muted })
        .when(active, |el| el.font_weight(FontWeight::MEDIUM))
        .when(active, |el| {
            el.bg(ui.elevated).border_1().border_color(if many {
                ui.island_border
            } else {
                ui.divider
            })
        })
        .when(!active, |el| {
            el.border_1()
                .border_color(gpui::transparent_black())
                .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
        })
        .tooltip(ui::tooltip(tooltip_title, None))
        .on_click(move |_, window, cx| {
            on_select(BoardCommand::Select(select_id.clone()), window, cx);
        })
        .on_mouse_up(MouseButton::Middle, move |_: &MouseUpEvent, window, cx| {
            cx.stop_propagation();
            on_middle(BoardCommand::RequestRemove(middle_id.clone()), window, cx);
        })
        .when(show_icon, |el| {
            el.child(
                icon(glyph, if active { ui.text_soft } else { ui.text_muted })
                    .size(px(13.))
                    .flex_none(),
            )
        })
        .child(div().flex_1().min_w_0().truncate().child(title))
        .when(unread, |el| {
            el.child(div().flex_none().size(px(6.)).rounded_full().bg(ui.accent))
        })
        .child(close_btn)
        .into_any_element()
}

fn tab_close_button(
    idx: usize,
    board_id: String,
    active: bool,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
) -> AnyElement {
    let ui = ctx.ui;
    let on_close = on_cmd.clone();
    let close_btn_id = SharedString::from(format!("{}-board-tab-close-{idx}", ctx.scope));
    let close_group = SharedString::from(format!("{}-bt-close-{idx}", ctx.scope));
    div()
        .id(close_btn_id)
        .group(close_group.clone())
        .flex_none()
        .size(px(16.))
        .rounded(px(ui::RADIUS_XS))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(ui.pressed))
        .active(motion::press)
        .tooltip(ui::tooltip(tr("Close board"), None))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_close(BoardCommand::RequestRemove(board_id.clone()), window, cx);
        })
        .child(
            icon(IconName::Close, if active { ui.text_muted } else { ui.dim })
                .size(px(11.))
                .group_hover(close_group, move |s| s.text_color(ui.foreground)),
        )
        .into_any_element()
}

fn render_freshness(deck: &Deck, ctx: &BoardRenderContext) -> Option<AnyElement> {
    let board = deck.current()?;
    let now = Instant::now();
    let ui = ctx.ui;
    if deck.shown_by_agent(now) {
        let label = trf("{0} is showing", &[&ctx.agent_name]);
        return Some(
            div()
                .flex_none()
                .px(px(6.))
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(12.))
                .text_color(ui.text_muted)
                .whitespace_nowrap()
                .child(icon(ctx.agent_icon, ui.text_muted).size(px(14.)))
                .child(label)
                .into_any_element(),
        );
    }
    let updated_at = board.updated_at()?;
    let text = match freshness_at(updated_at, now) {
        Freshness::JustNow => tr("updated just now").to_string(),
        Freshness::Seconds(secs) => trf("{0} s ago", &[&secs.to_string()]),
        Freshness::Minutes(mins) => trf("{0} min ago", &[&mins.to_string()]),
    };
    Some(
        div()
            .flex_none()
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(5.))
            .text_size(px(12.))
            .text_color(ui.text_muted)
            .whitespace_nowrap()
            .child(div().flex_none().size(px(6.)).rounded_full().bg(ui.success))
            .child(text)
            .into_any_element(),
    )
}

fn render_controls(
    deck: &Deck,
    board_width: f32,
    state: &BoardViewState,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
    cx: &App,
) -> AnyElement {
    let ui = ctx.ui;
    let full = deck.placement() == Placement::Full;
    let full_tip = if full {
        tr("Back to conversation")
    } else {
        tr("Full tab")
    };
    let full_icon = if full {
        IconName::CollapseAll
    } else {
        IconName::ExpandAll
    };
    let network = network_control(deck, board_width, state, ctx, on_cmd);
    let annotate = deck
        .current()
        .is_some()
        .then(|| annotate_button(board_width, ctx, on_cmd, cx));
    let on_menu = on_cmd.clone();
    let on_full = on_cmd.clone();
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(2.))
        .children(network)
        .children(annotate)
        .children(deck.current().map(|board| {
            if board.document().preview().is_some() {
                let reload = on_cmd.clone();
                return ui::icon_button(
                    SharedString::from(format!("{}-reload-preview", ctx.scope)),
                    IconName::Refresh,
                    ui,
                )
                .tooltip(ui::tooltip(tr("Reload local preview"), None))
                .on_click(move |_, window, cx| reload(BoardCommand::ReloadPreview, window, cx))
                .into_any_element();
            }
            let shared = state.saved.get(board.id()).map(|(_, shared)| *shared);
            bookmark_button(board.id().to_owned(), shared, ctx, on_cmd)
        }))
        .child(
            ui::icon_button(
                SharedString::from(format!("{}-board-menu", ctx.scope)),
                IconName::More,
                ui,
            )
            .tooltip(ui::tooltip(tr("Board placement and options"), None))
            .on_click(move |_, window, cx| on_menu(BoardCommand::ToggleMenu, window, cx)),
        )
        .child(div().w(px(1.)).h(px(16.)).mx(px(4.)).bg(ui.divider))
        .when(
            !full || ctx.chat_width >= crate::WIDE_CHAT_THRESHOLD,
            |el| {
                el.child(
                    ui::icon_button(
                        SharedString::from(format!("{}-board-full", ctx.scope)),
                        full_icon,
                        ui,
                    )
                    .tooltip(ui::tooltip(full_tip, None))
                    .on_click(move |_, window, cx| on_full(BoardCommand::ToggleFull, window, cx)),
                )
            },
        )
        .child(corner_button(ctx, on_cmd, cx))
        .into_any_element()
}

fn network_control(
    deck: &Deck,
    board_width: f32,
    state: &BoardViewState,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
) -> Option<AnyElement> {
    let board = deck
        .current()
        .filter(|b| b.document().preview().is_none())?;
    let empty = BoardNetworkView::default();
    let view = if state.network().applies_to(Some(board.id())) {
        state.network()
    } else {
        &empty
    };
    let cmd = on_cmd.clone();
    Some(render_network_button(
        &ctx.scope,
        view,
        board_width >= 520.,
        ctx.ui,
        Rc::new(move |action, win, cx| cmd(BoardCommand::Network(action), win, cx)),
    ))
}

fn annotate_button(
    board_width: f32,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
    cx: &App,
) -> AnyElement {
    let ui = ctx.ui;
    let on_mark = on_cmd.clone();
    let show_word = board_width >= 560.;
    div()
        .id(SharedString::from(format!("{}-board-annotate", ctx.scope)))
        .h(px(26.))
        .px(px(if show_word { 8. } else { 6. }))
        .rounded(px(6.))
        .flex()
        .items_center()
        .gap(px(5.))
        .text_size(px(12.5))
        .text_color(ui.text_soft)
        .cursor_pointer()
        .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
        .active(motion::press)
        .tooltip(ui::tooltip(
            tr("Mark a spot on the page and write what to change"),
            ui::shortcut_for(&AnnotateBoard, cx),
        ))
        .on_click(move |_, window, cx| on_mark(BoardCommand::ToggleAnnotate, window, cx))
        .child(icon(IconName::Pencil, ui.text_soft).size(px(14.)))
        .when(show_word, |el| el.child(tr("Mark up")))
        .into_any_element()
}

fn with_corner(
    bar: AnyElement,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
    cx: &App,
) -> AnyElement {
    div()
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .pr(px(6.))
        .child(div().flex_1().min_w_0().overflow_hidden().child(bar))
        .child(corner_button(ctx, on_cmd, cx))
        .into_any_element()
}

fn corner_button(ctx: &BoardRenderContext, on_cmd: &BoardCommandCallback, cx: &App) -> AnyElement {
    let on_tuck = on_cmd.clone();
    ui::icon_button(
        SharedString::from(format!("{}-board-collapse", ctx.scope)),
        IconName::PlaceMini,
        ctx.ui,
    )
    .tooltip(ui::tooltip(
        tr("Collapse to corner"),
        ui::shortcut_for(&ToggleBoard, cx),
    ))
    .on_click(move |_, window, cx| on_tuck(BoardCommand::Tuck, window, cx))
    .into_any_element()
}

fn bookmark_button(
    board_id: String,
    shared: Option<bool>,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
) -> AnyElement {
    let ui = ctx.ui;
    let tip = match shared {
        None => tr("Save board"),
        Some(false) => tr("Saved in this project"),
        Some(true) => tr("Saved for all projects"),
    };
    let on_cmd = on_cmd.clone();
    let color = if shared.is_some() {
        ui.accent_text
    } else {
        ui.text_muted
    };
    div()
        .id(SharedString::from(format!("{}-board-bookmark", ctx.scope)))
        .flex_none()
        .size(px(ui::ICON_BUTTON_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ui::RADIUS_SM))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .active(move |style| motion::press(style.bg(ui.pressed)))
        .tooltip(ui::tooltip(tip, None))
        .on_click(move |_, window, cx| {
            on_cmd(BoardCommand::BeginSave(board_id.clone()), window, cx);
        })
        .child(bookmark(shared.is_some(), color))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_width_keeps_close_buttons_reachable_for_long_titles_in_narrow_windows() {
        // Three tabs in a narrow 340 pt area each keep >= MIN_TAB_WIDTH.
        let narrow = compute_tab_max_width(340., 3);
        assert!((MIN_TAB_WIDTH..=120.).contains(&narrow));
        // Six tabs in a tiny 220 pt area clamp at MIN_TAB_WIDTH and scroll horizontally.
        assert_eq!(compute_tab_max_width(220., 6), MIN_TAB_WIDTH);
        // Three tabs in a wide 700 pt area cap at MAX_MULTI_TAB_WIDTH.
        assert_eq!(compute_tab_max_width(700., 3), MAX_MULTI_TAB_WIDTH);
        // Single tab expands up to MAX_SINGLE_TAB_WIDTH.
        assert_eq!(compute_tab_max_width(400., 1), MAX_SINGLE_TAB_WIDTH);
    }
}

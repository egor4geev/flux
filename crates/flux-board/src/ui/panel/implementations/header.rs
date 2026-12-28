use std::time::Instant;

use gpui::prelude::*;
use gpui::{AnyElement, App, FontWeight, SharedString, div, px};

use crate::actions::{AnnotateBoard, ToggleBoard};
use crate::model::implementations::geometry::freshness_at;
use crate::ui::panel::implementations::save_form::bookmark;
use crate::ui::panel::{BoardCommand, BoardCommandCallback, BoardRenderContext, BoardViewState};
use crate::{Deck, Freshness, Placement};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion;

const HEADER_HEIGHT: f32 = 41.;

/// Renders the 41 pt board header: page tabs, freshness label, options menu, full-tab & collapse.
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
    let tabs = render_tabs(deck, state, ctx, on_cmd);
    let freshness = (board_width >= 560.)
        .then(|| render_freshness(deck, ctx))
        .flatten();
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
        .gap(px(2.))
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
    let many = deck.boards().len() > 1;
    let current_id = deck.current().map(|b| b.id());
    div()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .items_center()
        .gap(px(2.))
        .children(deck.boards().iter().enumerate().map(|(idx, board)| {
            let active = current_id == Some(board.id());
            let board_id = board.id().to_string();
            let title = SharedString::from(state.display_title(board).to_string());
            let unread = board.has_unread() && !active;
            let on_cmd = on_cmd.clone();
            let tab_id = SharedString::from(format!("{}-board-tab-{idx}", ctx.scope));
            div()
                .id(tab_id)
                .h(px(27.))
                .px(px(9.))
                .min_w_0()
                .max_w(px(220.))
                .rounded(px(7.))
                .flex()
                .items_center()
                .gap(px(7.))
                .text_size(px(13.))
                .cursor_pointer()
                .text_color(if active { ui.foreground } else { ui.text_muted })
                .when(active, |el| el.font_weight(FontWeight::MEDIUM))
                .when(many && active, |el| {
                    el.bg(ui.elevated).border_1().border_color(ui.island_border)
                })
                .when(!active, |el| {
                    el.hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
                })
                .active(motion::press)
                .on_click(move |_, window, cx| {
                    on_cmd(BoardCommand::Select(board_id.clone()), window, cx);
                })
                .child(
                    icon(
                        IconName::Easel,
                        if active { ui.text_soft } else { ui.text_muted },
                    )
                    .size(px(14.))
                    .flex_none(),
                )
                .child(div().min_w_0().truncate().child(title))
                .when(unread, |el| {
                    el.child(div().flex_none().size(px(6.)).rounded_full().bg(ui.accent))
                })
        }))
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
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .text_color(ui.text_muted)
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
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.))
            .text_color(ui.text_muted)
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
    let annotate = deck.current().is_some().then(|| {
        let on_mark = on_cmd.clone();
        let show_word = board_width >= 480.;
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
    });
    let on_menu = on_cmd.clone();
    let on_full = on_cmd.clone();
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(2.))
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

use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, MouseButton, MouseDownEvent, SharedString, div, px};

use crate::api::LogicalRect;
use crate::model::implementations::annotations::{
    format_spot_coords, normalized_to_stage_local, point_to_normalized, popover_position,
};
use crate::ui::panel::{BoardCommand, BoardCommandCallback, BoardRenderContext, BoardViewState};
use crate::{AnnotationDraft, BoardAnnotation, Deck};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::motion::{self, Appear};
use flux_base::popup;
use flux_base::theme::{self, UiColors};

const PIN_SIZE: f32 = 22.;
const POPOVER_MAX_WIDTH: f32 = 280.;
const POPOVER_EST_HEIGHT: f32 = 104.;

/// Renders the GPUI annotation layer over the snapshot stage: numbered pins for staged notes of
/// the active board, full-stage crosshair click capture while in annotation mode, and the floating
/// note input popover clamped inside the stage bounds.
pub(in crate::ui::panel) fn render_annotation_layer(
    deck: &Deck,
    state: &BoardViewState,
    ctx: &BoardRenderContext,
    note_input: Option<AnyElement>,
    on_cmd: &BoardCommandCallback,
) -> Option<AnyElement> {
    let board = deck.current()?;
    let annotating = state.is_annotating();
    let board_id = board.id();
    let staged: Vec<(usize, &BoardAnnotation)> = state
        .annotations()
        .iter()
        .enumerate()
        .filter(|(_, item)| item.board_id == board_id)
        .collect();
    if !annotating && staged.is_empty() {
        return None;
    }
    let stage_bounds = state
        .stage_bounds_cell()
        .get()
        .map(LogicalRect::from_gpui)?;
    if stage_bounds.is_empty() {
        return None;
    }
    let snap_size = Some(state.snapshot_size_for(board)?);
    let ui = ctx.ui;
    let pins: Vec<AnyElement> = staged
        .iter()
        .map(|(idx, note)| {
            let (px_x, px_y) = normalized_to_stage_local(note.x, note.y, stage_bounds, snap_size);
            render_pin(idx + 1, px_x, px_y, false, ui)
        })
        .collect();
    let active_draft = state
        .annotation_draft()
        .filter(|draft| annotating && draft.board_id == board_id);
    let draft_pin = active_draft.map(|draft| {
        let (px_x, px_y) = normalized_to_stage_local(draft.x, draft.y, stage_bounds, snap_size);
        render_pin(state.annotations().len() + 1, px_x, px_y, true, ui)
    });
    let popover = active_draft.and_then(|draft| {
        let input = note_input?;
        let (px_x, px_y) = normalized_to_stage_local(draft.x, draft.y, stage_bounds, snap_size);
        Some(render_popover(
            draft,
            state.annotations().len() + 1,
            px_x,
            px_y,
            stage_bounds,
            ctx,
            input,
            on_cmd,
        ))
    });
    let layer = spot_layer(state, active_draft.is_some(), snap_size, ctx, on_cmd);
    Some(
        layer
            .when_some(state.highlight, |el, rect| {
                let frame = crate::content_rect(stage_bounds, snap_size);
                el.child(
                    div()
                        .absolute()
                        .left(px(frame.x - stage_bounds.x + rect.x * frame.width))
                        .top(px(frame.y - stage_bounds.y + rect.y * frame.height))
                        .w(px(frame.width * rect.width))
                        .h(px(frame.height * rect.height))
                        .rounded(px(3.))
                        .border_2()
                        .border_color(ui.accent)
                        .bg(UiColors::tint(ui.accent, 0.11)),
                )
            })
            .children(pins)
            .children(draft_pin)
            .children(popover)
            .into_any_element(),
    )
}

fn render_pin(number: usize, x: f32, y: f32, draft: bool, ui: UiColors) -> AnyElement {
    let half = PIN_SIZE * 0.5;
    let ring = if draft { ui.accent } else { ui.editor };
    div()
        .absolute()
        .left(px(x - half))
        .top(px(y - half))
        .size(px(PIN_SIZE))
        .rounded_full()
        .bg(ui.accent)
        .border_2()
        .border_color(ring)
        .shadow_sm()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ui.accent_label())
        .child(number.to_string())
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_popover(
    draft: &AnnotationDraft,
    number: usize,
    pin_x: f32,
    pin_y: f32,
    stage: LogicalRect,
    ctx: &BoardRenderContext,
    note_input: AnyElement,
    on_cmd: &BoardCommandCallback,
) -> AnyElement {
    let ui = ctx.ui;
    let width = POPOVER_MAX_WIDTH.min((stage.width - 20.).max(180.));
    let (left, top) = popover_position(
        pin_x,
        pin_y,
        stage.width,
        stage.height,
        width,
        POPOVER_EST_HEIGHT + if draft.screenshot.is_some() { 25. } else { 0. },
    );
    let selector = draft
        .element
        .as_deref()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
        .and_then(|v| {
            v.get("css")?.as_str().map(|s| {
                s.chars()
                    .filter(|c| !c.is_control())
                    .take(60)
                    .collect::<String>()
            })
        });
    let title = format!(
        "{} · {}",
        selector.as_ref().unwrap_or(&draft.board_title),
        format_spot_coords(draft.x, draft.y)
    );
    let card = popup::panel(ui)
        .id(SharedString::from(format!("{}-board-note-pop", ctx.scope)))
        .w(px(width))
        .p(px(10.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .cursor_default()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(render_popover_header(number, title, ctx, on_cmd))
        .when(draft.screenshot.is_some(), |panel| {
            panel.child(div().text_size(px(11.)).text_color(ui.text_muted).child(
                if selector.is_some() {
                    tr("Element and screenshot attached")
                } else {
                    tr("Screenshot attached")
                },
            ))
        })
        .child(div().w_full().child(note_input))
        .child(render_popover_actions(ctx, on_cmd));
    let pop = Appear::pop((0.2, 0.)).apply(
        SharedString::from(format!("{}-board-note-pop-appear", ctx.scope)),
        card,
    );
    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .child(pop)
        .into_any_element()
}

fn render_popover_header(
    number: usize,
    title: String,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
) -> AnyElement {
    let ui = ctx.ui;
    let on_cancel = on_cmd.clone();
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .flex_none()
                .size(px(18.))
                .rounded_full()
                .bg(ui.accent)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(10.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ui.accent_label())
                .child(number.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.foreground)
                .child(title),
        )
        .child(
            ui::icon_button(
                SharedString::from(format!("{}-board-note-close", ctx.scope)),
                IconName::Close,
                ui,
            )
            .size(px(20.))
            .tooltip(ui::tooltip(tr("Cancel"), Some("Esc".into())))
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                on_cancel(BoardCommand::CancelAnnotationDraft, window, cx);
            }),
        )
        .into_any_element()
}

fn render_popover_actions(ctx: &BoardRenderContext, on_cmd: &BoardCommandCallback) -> AnyElement {
    let ui = ctx.ui;
    let on_cancel = on_cmd.clone();
    let on_add = on_cmd.clone();
    div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(6.))
        .child(
            div()
                .id(SharedString::from(format!(
                    "{}-board-note-cancel",
                    ctx.scope
                )))
                .h(px(25.))
                .px(px(10.))
                .rounded(px(7.))
                .bg(ui.elevated)
                .border_1()
                .border_color(ui.divider)
                .flex()
                .items_center()
                .text_size(px(theme::TEXT_SM))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.foreground)
                .cursor_pointer()
                .hover(move |s| s.bg(ui.hover))
                .active(motion::press)
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    on_cancel(BoardCommand::CancelAnnotationDraft, window, cx);
                })
                .child(tr("Cancel")),
        )
        .child(
            div()
                .id(SharedString::from(format!("{}-board-note-add", ctx.scope)))
                .h(px(25.))
                .px(px(11.))
                .rounded(px(7.))
                .bg(ui.accent)
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(theme::TEXT_SM))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.accent_label())
                .cursor_pointer()
                .hover(|s| s.opacity(0.92))
                .active(motion::press)
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    on_add(BoardCommand::CommitAnnotationDraft, window, cx);
                })
                .child(icon(IconName::Check, ui.accent_label()).size(px(12.)))
                .child(tr("Add")),
        )
        .into_any_element()
}

fn spot_layer(
    state: &BoardViewState,
    has_draft: bool,
    snap_size: Option<(u32, u32)>,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
) -> gpui::Stateful<gpui::Div> {
    let mut layer = div()
        .id(SharedString::from(format!(
            "{}-board-annotate-layer",
            ctx.scope
        )))
        .absolute()
        .inset_0();
    if state.is_annotating() {
        let hover = on_cmd.clone();
        let bounds = state.stage_bounds_cell();
        if !has_draft {
            layer = layer.on_mouse_move(move |event, win, cx| {
                let Some(rect) = bounds.get().map(LogicalRect::from_gpui) else {
                    return;
                };
                if let Some((x, y)) = point_to_normalized(
                    event.position.x.into(),
                    event.position.y.into(),
                    rect,
                    snap_size,
                ) {
                    hover(BoardCommand::HoverAnnotationSpot { x, y }, win, cx);
                }
            });
        }
        let stage_cell = state.stage_bounds_cell();
        let on_pick = on_cmd.clone();

        layer = layer.cursor_crosshair().on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                if has_draft {
                    on_pick(BoardCommand::CancelAnnotationDraft, window, cx);
                    return;
                }
                let Some(bounds) = stage_cell.get().map(LogicalRect::from_gpui) else {
                    return;
                };
                if let Some((x, y)) = point_to_normalized(
                    f32::from(event.position.x),
                    f32::from(event.position.y),
                    bounds,
                    snap_size,
                ) {
                    on_pick(BoardCommand::PickAnnotationSpot { x, y }, window, cx);
                }
            },
        );
    }
    layer
}

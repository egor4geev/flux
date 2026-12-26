use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, ImageSource, ObjectFit, SharedString, canvas, div, img, px};

use crate::api::SurfaceMode;
use crate::ui::panel::implementations::rendering::board_surface_color;
use crate::ui::panel::{BoardRenderContext, BoardViewState};
use crate::{Board, Deck};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};

/// Renders the board's stage area: empty state, opaque backing / PNG snapshot, or live native slot,
/// plus the bounds canvas that reports exact window logical pixels to the host.
pub(in crate::ui::panel) fn render_stage(
    deck: &Deck,
    state: &BoardViewState,
    ctx: &BoardRenderContext,
) -> AnyElement {
    let surface = state.compute_surface_geometry(deck);
    let mode = surface.surface_mode(state.native_cutout());
    let bg = board_surface_color(ctx.ui, ctx.dark);
    let body = match deck.current() {
        None => render_empty(ctx),
        Some(board) => match mode {
            SurfaceMode::Live => {
                let radius = surface.corner_radius;
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| window.paint_native_surface(bounds, px(radius)),
                )
                .size_full()
                .into_any_element()
            }
            SurfaceMode::OpaqueBacking | SurfaceMode::SnapshotFallback => {
                render_static_surface(board, state, ctx)
            }
        },
    };
    let stage_cell = state.stage_bounds_cell();
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_hidden()
        .when(mode != SurfaceMode::Live, |stage| stage.bg(bg))
        .child(body)
        .child(
            canvas(
                move |bounds, _, _| {
                    stage_cell.set(Some(bounds));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .into_any_element()
}

fn render_empty(ctx: &BoardRenderContext) -> AnyElement {
    let ui = ctx.ui;
    div()
        .size_full()
        .p(px(24.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .child(
            div()
                .mb(px(4.))
                .child(icon(IconName::Board, ui.accent).size(px(30.))),
        )
        .child(
            div()
                .text_size(px(17.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ui.foreground)
                .child(tr("Agent hasn’t shown anything yet")),
        )
        .child(
            div()
                .max_w(px(340.))
                .text_center()
                .text_size(px(13.))
                .text_color(ui.text_muted)
                .child(tr(
                    "When the agent has something to show, the board will open automatically.",
                )),
        )
        .into_any_element()
}

fn render_static_surface(
    board: &Board,
    state: &BoardViewState,
    ctx: &BoardRenderContext,
) -> AnyElement {
    if let Some(image) = state.decoded_image_for(board) {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                img(ImageSource::Render(image))
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element();
    }
    let ui = ctx.ui;
    let subtitle = match board.last_error() {
        Some(err) => SharedString::from(err.to_string()),
        None => SharedString::from(tr("Preparing page…")),
    };
    let subtitle_color = if board.last_error().is_some() {
        ui.error
    } else {
        ui.text_muted
    };
    div()
        .size_full()
        .p(px(24.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .child(icon(IconName::Board, ui.text_muted).size(px(24.)))
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.foreground)
                .child(SharedString::from(board.title().to_string())),
        )
        .child(
            div()
                .max_w(px(360.))
                .text_center()
                .text_size(px(12.5))
                .text_color(subtitle_color)
                .child(subtitle),
        )
        .into_any_element()
}

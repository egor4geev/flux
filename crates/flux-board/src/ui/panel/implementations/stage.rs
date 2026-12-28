use gpui::prelude::*;
use gpui::{
    AnyElement, Focusable, FontWeight, ImageSource, MouseButton, ObjectFit, SharedString, canvas,
    div, img, px,
};

use crate::api::{LogicalRect, SurfaceMode};
use crate::ui::panel::implementations::annotations_overlay::render_annotation_layer;
use crate::ui::panel::implementations::rendering::board_surface_color;
use crate::ui::panel::{BoardCommandCallback, BoardRenderContext, BoardViewState};
use crate::{Board, Deck};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};

/// Renders the board's stage area: empty state, opaque backing / PNG snapshot, or live native slot,
/// plus the bounds canvas that reports exact window logical pixels to the host.
pub(in crate::ui::panel) fn render_stage(
    deck: &Deck,
    state: &BoardViewState,
    ctx: &BoardRenderContext,
    note_input: Option<AnyElement>,
    on_cmd: &BoardCommandCallback,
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
    let overlay = (mode != SurfaceMode::Live)
        .then(|| render_annotation_layer(deck, state, ctx, note_input, on_cmd))
        .flatten();
    let stage_cell = state.stage_bounds_cell();
    let on_resize = state.stage_resize_callback();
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
                move |bounds, win, cx| {
                    win.insert_hitbox(bounds, gpui::HitboxBehavior::NativeSurface);
                    let prev = stage_cell.replace(Some(bounds));
                    let changed = prev.is_none_or(|p| {
                        !LogicalRect::from_gpui(p).approx_eq(LogicalRect::from_gpui(bounds))
                    });
                    if changed && let Some(notify) = &on_resize {
                        notify(cx);
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .children(overlay)
        // The page is a noninteractive preview while naming a board. Clicking it should
        // leave Enter and Escape on the save form, never move focus to the composer.
        .when_some(state.save_form.as_ref(), |stage, form| {
            let input = form.input.clone();
            stage.child(div().absolute().inset_0().occlude().on_mouse_down(
                MouseButton::Left,
                move |_, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    window.focus(&input.focus_handle(cx));
                },
            ))
        })
        .into_any_element()
}

fn render_empty(ctx: &BoardRenderContext) -> AnyElement {
    let ui = ctx.ui;
    let compact = ctx.chat_height < 560. || ctx.chat_width < 520.;
    let (pad_y, gap, icon_sz, title_sz, sub_sz) = if compact {
        (10., 4., 22., 14., 12.)
    } else {
        (24., 8., 30., 17., 13.)
    };
    div()
        .size_full()
        .px(px(20.))
        .py(px(pad_y))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(gap))
        .child(
            div()
                .mb(px(if compact { 0. } else { 4. }))
                .child(icon(IconName::Easel, ui.accent).size(px(icon_sz))),
        )
        .child(
            div()
                .text_center()
                .text_size(px(title_sz))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ui.foreground)
                .child(tr("Agent hasn’t shown anything yet")),
        )
        .child(
            div()
                .max_w(px(340.))
                .text_center()
                .text_size(px(sub_sz))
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
        .child(icon(IconName::Easel, ui.text_muted).size(px(24.)))
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.foreground)
                .child(SharedString::from(state.display_title(board).to_string())),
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

//! Stage geometry and shared snapshot surface for the active and outgoing preview.

use flux_base::components as ui;
use flux_base::icons::icon;
use flux_base::theme::UiColors;
use gpui::prelude::*;
use gpui::{ClickEvent, Context, Div, ObjectFit, Stateful, div, img, px};

use crate::api::gallery::{GalleryEvent, SavedBoardSummary};
use crate::ui::gallery::structs::board_gallery::BoardGallery;

pub(in crate::ui::gallery) fn viewer_center_card(
    board: &SavedBoardSummary,
    main_img: Option<std::sync::Arc<gpui::RenderImage>>,
    (card_w, card_h): (f32, f32),
    ui: UiColors,
    cx: &mut Context<BoardGallery>,
) -> Stateful<Div> {
    let card_board_id = board.id.clone();
    viewer_image(board, main_img, (card_w, card_h), ui)
        .id("gallery-viewer-card")
        .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
            cx.stop_propagation();
            if event.click_count() >= 2 {
                cx.emit(GalleryEvent::OpenFullScreen {
                    id: card_board_id.clone(),
                });
            }
        }))
}

pub(in crate::ui::gallery) fn viewer_image(
    board: &SavedBoardSummary,
    main_img: Option<std::sync::Arc<gpui::RenderImage>>,
    (card_w, card_h): (f32, f32),
    ui: UiColors,
) -> Div {
    let thumb_bg = if board.is_site {
        gpui::white()
    } else {
        ui.island
    };
    div()
        .w(px(card_w))
        .h(px(card_h))
        .rounded(px(13.))
        .overflow_hidden()
        .bg(thumb_bg)
        .border_1()
        .border_color(ui.elevated_border)
        .shadow(ui::popover_shadow(ui))
        .flex()
        .items_center()
        .justify_center()
        .child(match main_img {
            Some(image) => img(image)
                .w_full()
                .h_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => icon(board.category.icon(), ui.dim)
                .size(px(48.))
                .into_any_element(),
        })
}

pub(in crate::ui::gallery) fn compute_stage_box(
    aspect_ratio: f32,
    viewport_w: f32,
    viewport_h: f32,
) -> (f32, f32) {
    let margin_x = if viewport_w <= 860. { 64. } else { 128. };
    let room_w = (viewport_w - margin_x).clamp(240., 1120.);
    let room_h = (viewport_h - 210.).clamp(200., 760.);
    let mut w = room_w;
    let mut h = w / aspect_ratio.max(0.2);
    if h > room_h {
        h = room_h;
        w = h * aspect_ratio.max(0.2);
    }
    (w.round(), h.round())
}

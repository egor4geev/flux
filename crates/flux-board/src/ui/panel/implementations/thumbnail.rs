use gpui::prelude::*;
use gpui::{
    AnyElement, App, CursorStyle, FontWeight, ImageSource, MouseButton, MouseDownEvent, ObjectFit,
    SharedString, div, img, px,
};

use crate::actions::DismissBoard;
use crate::model::implementations::geometry::{
    NARROW_THUMBNAIL_THRESHOLD, THUMBNAIL_FOOTER_HEIGHT, THUMBNAIL_HEIGHT, THUMBNAIL_WIDTH,
    fling_opacity,
};
use crate::ui::panel::implementations::rendering::board_surface_color;
use crate::ui::panel::{BoardCommand, BoardCommandCallback, BoardRenderContext, BoardViewState};
use crate::{Board, Deck};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::motion::{self, TransitionExt};

const THUMB_GROUP: &str = "board-thumbnail";

/// Renders the floating top-right thumbnail (wide 188×128 card or narrow 34 pt pill) with
/// hover-revealed close button, bottom-left stretch corner grip, and right-swipe fling gesture.
pub(in crate::ui::panel) fn render_thumbnail(
    deck: &Deck,
    state: &BoardViewState,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
    cx: &App,
) -> Option<AnyElement> {
    let board = deck.current()?;
    let stretching = state.stretching();
    let narrow = ctx.chat_width < NARROW_THUMBNAIL_THRESHOLD && stretching.is_none();
    let flinging = state.flinging().filter(|f| f.active);
    let fling_dx = flinging.map_or(0., |f| f.dx);
    let opacity = fling_opacity(fling_dx);
    let card = if narrow {
        render_narrow_pill(board, deck.has_news(), state, ctx, on_cmd, cx)
    } else {
        render_wide_card(board, deck.has_news(), state, ctx, on_cmd, cx)
    };
    let id = SharedString::from(format!("{}-board-thumb-motion", ctx.scope));
    let positioned = if flinging.is_some() {
        div()
            .absolute()
            .top(px(12.))
            .right(px(12. - fling_dx))
            .opacity(opacity)
            .child(card)
            .into_any_element()
    } else {
        div()
            .absolute()
            .top(px(12.))
            .with_transition(
                id,
                (0.0_f32, 1.0_f32),
                motion::POP,
                move |wrap, (dx, op)| wrap.right(px(12. - dx)).opacity(op),
            )
            .child(card)
            .into_any_element()
    };
    Some(positioned)
}

fn render_wide_card(
    board: &Board,
    has_news: bool,
    state: &BoardViewState,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
    cx: &App,
) -> AnyElement {
    let ui = ctx.ui;
    let stretching = state.stretching();
    let width = stretching.map_or(THUMBNAIL_WIDTH, |s| s.card_width);
    let height = stretching.map_or(THUMBNAIL_HEIGHT, |s| s.card_height);
    let border_color = if has_news {
        ui.accent
    } else {
        ui.island_border
    };
    let preview = render_preview_image(board, state, ctx);
    let footer = render_card_footer(state.display_title(board), has_news, ctx);
    let dismiss = (stretching.is_none()).then(|| render_dismiss_button(ctx, on_cmd, cx, false));
    let grip = render_stretch_grip(ctx, on_cmd);
    let on_open = on_cmd.clone();
    let on_down = on_cmd.clone();
    let on_rclick = on_cmd.clone();
    div()
        .id(SharedString::from(format!("{}-board-thumb", ctx.scope)))
        .group(THUMB_GROUP)
        .relative()
        .w(px(width))
        .h(px(height))
        .rounded(px(12.))
        .overflow_hidden()
        .bg(board_surface_color(ui, ctx.dark))
        .border_1()
        .border_color(border_color)
        .shadow(ui::popover_shadow(ui))
        .flex()
        .flex_col()
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, window, cx| {
                on_down(
                    BoardCommand::StartFling {
                        start_x: f32::from(event.position.x),
                    },
                    window,
                    cx,
                );
            },
        )
        .on_mouse_down(
            MouseButton::Right,
            move |event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                on_rclick(
                    BoardCommand::OpenMenuAt {
                        x: f32::from(event.position.x),
                        y: f32::from(event.position.y),
                    },
                    window,
                    cx,
                );
            },
        )
        .on_click(move |_, window, cx| {
            on_open(BoardCommand::Open, window, cx);
        })
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .child(preview),
        )
        .child(footer)
        .children(dismiss)
        .child(grip)
        .into_any_element()
}

fn render_narrow_pill(
    board: &Board,
    has_news: bool,
    state: &BoardViewState,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
    cx: &App,
) -> AnyElement {
    let ui = ctx.ui;
    let border_color = if has_news {
        ui.accent
    } else {
        ui.island_border
    };
    let on_open = on_cmd.clone();
    let on_down = on_cmd.clone();
    let on_rclick = on_cmd.clone();
    let mini_preview = div()
        .w(px(38.))
        .h(px(26.))
        .flex_none()
        .rounded(px(6.))
        .overflow_hidden()
        .border_1()
        .border_color(ui.island_border)
        .bg(board_surface_color(ui, ctx.dark))
        .child(render_preview_image(board, state, ctx));
    div()
        .id(SharedString::from(format!(
            "{}-board-thumb-pill",
            ctx.scope
        )))
        .group(THUMB_GROUP)
        .relative()
        .h(px(34.))
        .max_w(px((ctx.chat_width * 0.7).max(160.)))
        .pl(px(4.))
        .pr(px(30.))
        .rounded(px(10.))
        .bg(ui.elevated)
        .border_1()
        .border_color(border_color)
        .shadow(ui::popover_shadow(ui))
        .flex()
        .items_center()
        .gap(px(8.))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, window, cx| {
                on_down(
                    BoardCommand::StartFling {
                        start_x: f32::from(event.position.x),
                    },
                    window,
                    cx,
                );
            },
        )
        .on_mouse_down(
            MouseButton::Right,
            move |event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                on_rclick(
                    BoardCommand::OpenMenuAt {
                        x: f32::from(event.position.x),
                        y: f32::from(event.position.y),
                    },
                    window,
                    cx,
                );
            },
        )
        .on_click(move |_, window, cx| {
            on_open(BoardCommand::Open, window, cx);
        })
        .child(mini_preview)
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.foreground)
                .child(SharedString::from(state.display_title(board).to_string())),
        )
        .when(has_news, |el| {
            el.child(div().flex_none().size(px(7.)).rounded_full().bg(ui.accent))
        })
        .child(render_dismiss_button(ctx, on_cmd, cx, true))
        .into_any_element()
}

fn render_preview_image(
    board: &Board,
    state: &BoardViewState,
    ctx: &BoardRenderContext,
) -> AnyElement {
    if let Some(image) = state.decoded_image_for(board) {
        return img(ImageSource::Render(image))
            .size_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element();
    }
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(icon(IconName::Easel, ctx.ui.text_muted).size(px(20.)))
        .into_any_element()
}

fn render_card_footer(title: &str, has_news: bool, ctx: &BoardRenderContext) -> AnyElement {
    let ui = ctx.ui;
    let dot_id = SharedString::from(format!("{}-board-thumb-news", ctx.scope));
    div()
        .h(px(THUMBNAIL_FOOTER_HEIGHT))
        .flex_none()
        .w_full()
        .pl(px(15.))
        .pr(px(10.))
        .bg(ui.elevated)
        .border_t_1()
        .border_color(ui.divider)
        .flex()
        .items_center()
        .gap(px(6.))
        .child(
            icon(IconName::Easel, ui.text_muted)
                .size(px(13.))
                .flex_none(),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.foreground)
                .child(SharedString::from(title.to_string())),
        )
        .child(
            div()
                .flex_none()
                .size(px(7.))
                .rounded_full()
                .bg(ui.accent)
                .with_transition(
                    dot_id,
                    if has_news { 1.0_f32 } else { 0.0_f32 },
                    motion::BOUNCE,
                    |dot, scale| dot.opacity(scale),
                ),
        )
        .into_any_element()
}

fn render_dismiss_button(
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
    cx: &App,
    compact: bool,
) -> AnyElement {
    let ui = ctx.ui;
    let on_dismiss = on_cmd.clone();
    let offset = if compact { 6. } else { 5. };
    div()
        .id(SharedString::from(format!("{}-board-dismiss", ctx.scope)))
        .absolute()
        .top(px(offset))
        .right(px(offset))
        .size(px(22.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .when(!compact, |btn| {
            btn.bg(ui.elevated)
                .border_1()
                .border_color(ui.island_border)
                .shadow(ui::popover_shadow(ui))
        })
        .opacity(if compact { 0.85 } else { 0. })
        .group_hover(THUMB_GROUP, |s| s.opacity(1.))
        .hover(move |s| s.bg(ui.hover))
        .cursor_pointer()
        .active(motion::press)
        .tooltip(ui::tooltip(
            tr("Hide from screen"),
            ui::shortcut_for(&DismissBoard, cx),
        ))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_dismiss(BoardCommand::Dismiss, window, cx);
        })
        .child(icon(IconName::Close, ui.text_soft).size(px(10.)))
        .into_any_element()
}

fn render_stretch_grip(ctx: &BoardRenderContext, on_cmd: &BoardCommandCallback) -> AnyElement {
    let ui = ctx.ui;
    let on_start = on_cmd.clone();
    div()
        .id(SharedString::from(format!("{}-board-grip", ctx.scope)))
        .absolute()
        .left_0()
        .bottom_0()
        .size(px(26.))
        .cursor(CursorStyle::ResizeUpRightDownLeft)
        .tooltip(ui::tooltip(tr("Drag to resize"), None))
        .on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                on_start(
                    BoardCommand::StartStretch {
                        start_x: f32::from(event.position.x),
                        start_y: f32::from(event.position.y),
                    },
                    window,
                    cx,
                );
            },
        )
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .absolute()
                .left(px(4.))
                .bottom(px(4.))
                .size(px(8.))
                .border_b_2()
                .border_l_2()
                .border_color(ui.dim)
                .rounded_bl(px(5.)),
        )
        .into_any_element()
}

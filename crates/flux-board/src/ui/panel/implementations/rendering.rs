use gpui::prelude::*;
use gpui::{AnyElement, App, Hsla, SharedString, div, px};

use crate::ui::panel::implementations::header::render_header;
use crate::ui::panel::implementations::stage::render_stage;
use crate::ui::panel::{BoardCommandCallback, BoardRenderContext, BoardViewState};
use crate::{Deck, Placement};
use flux_base::motion::Appear;
use flux_base::theme::{self, UiColors};

/// Opaque theme-derived board surface matching the prototype's `--board` token across all themes.
pub fn board_surface_color(ui: UiColors, dark: bool) -> Hsla {
    if dark {
        ui.editor.blend(UiColors::tint(gpui::black(), 0.22))
    } else {
        ui.editor.blend(UiColors::tint(ui.frame, 0.46))
    }
}

/// Renders the open board container (`Side`, `Top`, or `Full`): rounded card, header, and stage.
pub fn render_open_board(
    deck: &Deck,
    state: &BoardViewState,
    board_width: f32,
    ctx: &BoardRenderContext,
    note_input: Option<AnyElement>,
    on_cmd: &BoardCommandCallback,
    cx: &App,
) -> AnyElement {
    let ui = ctx.ui;
    let annotating = state.is_annotating();
    let header = render_header(deck, state, board_width, ctx, on_cmd, cx);
    let stage = render_stage(deck, state, ctx, note_input, on_cmd);
    let card = div()
        .id(SharedString::from(format!("{}-board-panel", ctx.scope)))
        .relative()
        .size_full()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .rounded(px(12.))
        .overflow_hidden()
        .bg(board_surface_color(ui, ctx.dark))
        .when(annotating, |el| el.border_2().border_color(ui.accent))
        .when(!annotating, |el| {
            el.border_1().border_color(ui.island_border)
        })
        .font_family(theme::ui_font())
        .text_color(ui.foreground)
        .child(header)
        .child(stage);
    Appear::fade().apply(
        SharedString::from(format!("{}-board-appear", ctx.scope)),
        card,
    )
}

/// Renders the dashed accent preview outline while stretching the corner thumbnail.
pub fn render_ghost(state: &BoardViewState, ctx: &BoardRenderContext) -> Option<AnyElement> {
    let stretch = state.stretching()?;
    let target = stretch.target;
    if target.placement == Placement::Thumbnail {
        return None;
    }
    let ui = ctx.ui;
    let base = div()
        .absolute()
        .rounded(px(12.))
        .border_2()
        .border_color(UiColors::tint(ui.accent, 0.6))
        .bg(ui.accent_soft)
        .opacity(0.75);
    let element = match target.placement {
        Placement::Side => {
            let w = (ctx.chat_width * target.side_fraction - 9.).max(200.);
            base.top(px(9.)).right(px(9.)).bottom(px(9.)).w(px(w))
        }
        Placement::Top => {
            let h = (ctx.chat_height * target.top_fraction - 9.).max(140.);
            base.top(px(9.)).left(px(9.)).right(px(9.)).h(px(h))
        }
        Placement::Full => base.top(px(9.)).left(px(9.)).right(px(9.)).bottom(px(62.)),
        _ => return None,
    };
    Some(element.into_any_element())
}

pub fn render_thumbnail(
    deck: &Deck,
    state: &BoardViewState,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
    cx: &App,
) -> Option<AnyElement> {
    crate::ui::panel::implementations::thumbnail::render_thumbnail(deck, state, ctx, on_cmd, cx)
}

pub fn render_menu(
    deck: &Deck,
    state: &BoardViewState,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
    cx: &App,
) -> Option<AnyElement> {
    crate::ui::panel::implementations::menu::render_menu(deck, state, ctx, on_cmd, cx)
}

pub fn render_split_handle(
    vertical: bool,
    dragging: bool,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
) -> AnyElement {
    crate::ui::panel::implementations::split_handle::render_split_handle(
        vertical, dragging, ctx, on_cmd,
    )
}

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Corner, FontWeight, MouseButton, Point, SharedString, anchored, deferred, div,
    point, px,
};

use crate::actions::DismissBoard;
use crate::ui::panel::{BoardCommand, BoardCommandCallback, BoardRenderContext, BoardViewState};
use crate::{Deck, Placement, PlacementPreference};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::motion::Appear;
use flux_base::popup;
use flux_base::theme;

const MENU_WIDTH: f32 = 272.;

/// Renders the board's elevated placement and options menu (and a click-outside dismissal layer).
pub(in crate::ui::panel) fn render_menu(
    deck: &Deck,
    state: &BoardViewState,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
    cx: &App,
) -> Option<AnyElement> {
    if !state.is_menu_open() {
        return None;
    }
    let ui = ctx.ui;
    let close = on_cmd.clone();
    let anchor = resolve_anchor(state, ctx);
    let panel = popup::panel(ui)
        .w(px(MENU_WIDTH))
        .p(px(6.))
        .flex()
        .flex_col()
        .gap(px(1.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(menu_heading(tr("Where to keep"), ui))
        .children(placement_items(deck, ctx, on_cmd, cx))
        .child(ui::divider(ui).mx(px(6.)).my(px(4.)))
        .child(auto_open_row(deck.auto_open(), ctx, on_cmd))
        .children(deck.current().map(|board| {
            let id = board.id().to_string();
            div()
                .flex()
                .flex_col()
                .child(ui::divider(ui).mx(px(6.)).my(px(4.)))
                .child(placement_row(
                    "remove",
                    tr("Remove page from board"),
                    IconName::Close,
                    false,
                    None,
                    BoardCommand::Remove(id),
                    ctx,
                    on_cmd,
                ))
        }));
    let pop = Appear::pop((1., 0.)).apply(
        SharedString::from(format!("{}-board-menu-pop", ctx.scope)),
        panel,
    );
    let layer = div()
        .absolute()
        .inset_0()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            close(BoardCommand::CloseMenu, window, cx);
        })
        .child(
            anchored()
                .anchor(Corner::TopRight)
                .position(anchor)
                .snap_to_window_with_margin(px(popup::WINDOW_MARGIN))
                .child(pop),
        );
    Some(deferred(layer).with_priority(2).into_any_element())
}

fn placement_items(
    deck: &Deck,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
    cx: &App,
) -> Vec<AnyElement> {
    vec![
        placement_row(
            "auto",
            tr("Match chat width"),
            IconName::LayoutSplit,
            deck.preference() == PlacementPreference::Auto
                && matches!(deck.placement(), Placement::Side | Placement::Top),
            None,
            BoardCommand::SetPreference(PlacementPreference::Auto),
            ctx,
            on_cmd,
        ),
        placement_row(
            "side",
            tr("Next to conversation"),
            IconName::SplitRight,
            deck.preference() == PlacementPreference::Side && deck.placement() == Placement::Side,
            None,
            BoardCommand::SetPreference(PlacementPreference::Side),
            ctx,
            on_cmd,
        ),
        placement_row(
            "top",
            tr("On top"),
            IconName::SplitDown,
            deck.preference() == PlacementPreference::Top && deck.placement() == Placement::Top,
            None,
            BoardCommand::SetPreference(PlacementPreference::Top),
            ctx,
            on_cmd,
        ),
        placement_row(
            "full",
            tr("Full tab"),
            IconName::ExpandAll,
            deck.placement() == Placement::Full,
            None,
            BoardCommand::Place(Placement::Full),
            ctx,
            on_cmd,
        ),
        placement_row(
            "thumb",
            tr("Thumbnail in corner"),
            IconName::Fit,
            deck.placement() == Placement::Thumbnail,
            None,
            BoardCommand::Tuck,
            ctx,
            on_cmd,
        ),
        placement_row(
            "hide",
            tr("Hide from screen"),
            IconName::Hidden,
            deck.placement() == Placement::Hidden,
            ui::shortcut_for(&DismissBoard, cx),
            BoardCommand::Dismiss,
            ctx,
            on_cmd,
        ),
    ]
}

fn resolve_anchor(state: &BoardViewState, ctx: &BoardRenderContext) -> Point<gpui::Pixels> {
    if let Some(pos) = state.menu_anchor() {
        return pos;
    }
    if let Some(bounds) = state.chat_bounds_cell().get() {
        return point(
            bounds.origin.x + bounds.size.width - px(16.),
            bounds.origin.y + px(52.),
        );
    }
    point(px(ctx.chat_width - 16.), px(52.))
}

fn menu_heading(text: &'static str, ui: flux_base::theme::UiColors) -> AnyElement {
    div()
        .px(px(8.))
        .pt(px(4.))
        .pb(px(3.))
        .text_size(px(theme::TEXT_XS))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ui.text_muted)
        .child(text)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn placement_row(
    key: &str,
    label: &'static str,
    glyph: IconName,
    active: bool,
    shortcut: Option<SharedString>,
    cmd: BoardCommand,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
) -> AnyElement {
    let ui = ctx.ui;
    let on_cmd = on_cmd.clone();
    div()
        .id(SharedString::from(format!("{}-board-mi-{key}", ctx.scope)))
        .h(px(28.))
        .px(px(8.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(theme::TEXT_MD))
        .text_color(if active { ui.foreground } else { ui.text_soft })
        .cursor_pointer()
        .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_cmd(cmd.clone(), window, cx);
        })
        .child(
            icon(
                glyph,
                if active {
                    ui.accent_text
                } else {
                    ui.text_muted
                },
            )
            .size(px(14.)),
        )
        .child(div().flex_1().min_w_0().truncate().child(label))
        .children(shortcut.map(|keys| {
            div()
                .flex_none()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(keys)
        }))
        .when(active, |row| {
            row.child(
                icon(IconName::Check, ui.accent_text)
                    .size(px(13.))
                    .flex_none(),
            )
        })
        .into_any_element()
}

fn auto_open_row(
    enabled: bool,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
) -> AnyElement {
    let ui = ctx.ui;
    let on_cmd = on_cmd.clone();
    let knob_bg = if enabled { ui.accent } else { ui.divider };
    div()
        .id(SharedString::from(format!(
            "{}-board-mi-auto-open",
            ctx.scope
        )))
        .h(px(28.))
        .px(px(8.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(theme::TEXT_MD))
        .text_color(ui.text_soft)
        .cursor_pointer()
        .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_cmd(BoardCommand::ToggleAutoOpen, window, cx);
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(tr("Agent opens board automatically")),
        )
        .child(
            div()
                .flex_none()
                .w(px(28.))
                .h(px(16.))
                .p(px(2.))
                .rounded_full()
                .bg(knob_bg)
                .flex()
                .items_center()
                .when(enabled, |sw| sw.justify_end())
                .child(div().size(px(12.)).rounded_full().bg(ui.elevated)),
        )
        .into_any_element()
}

//! What lies over the panes once they are laid out: the buttons of the blocks, the bar of the current one.

use gpui::prelude::*;
use gpui::{Action, AnyElement, Bounds, ClickEvent, Context, Div, Pixels, Window, canvas, div, px};

use crate::model::merge::{Pane, Side};
use crate::ui::merge::implementations::columns::STRIP;
use crate::ui::merge::structs::columns::Columns;
use crate::ui::merge::{AcceptLeftChange, AcceptRightChange, MergeView, State};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, Theme, UiColors};

const BUTTON: f32 = 20.;

/// The bar at the left of the current block.
const BAR: f32 = 2.;

impl MergeView {
    /// The last child of the panes' row: it is made after they are laid out, where they are in this frame.
    pub(in crate::ui::merge) fn render_overlay(
        &self,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = cx.entity();
        canvas(
            move |bounds, window, cx| {
                let mut overlay = view.update(cx, |view, cx| view.overlay(bounds, window, cx));
                overlay.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
                overlay
            },
            |_, mut overlay, window, cx| overlay.paint(window, cx),
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    fn overlay(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let lh = theme::line_height();
        let scroll = self.settled(cx).y;
        let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let layer = div().relative().size_full().overflow_hidden();
        let State::Ready(panes) = &self.state else {
            return layer.into_any_element();
        };
        let columns = Columns::new(width);
        let mut over: Vec<AnyElement> = Vec::new();
        let first = panes
            .rows
            .partition_point(|(row, rows)| (row + rows) as f32 * lh <= scroll);
        for (index, (row, rows)) in panes.rows.iter().enumerate().skip(first) {
            let top = *row as f32 * lh - scroll;
            if top >= height {
                break;
            }
            if panes.current() == Some(index) {
                let bar = div()
                    .absolute()
                    .left_0()
                    .top(px(top))
                    .w(px(BAR))
                    .h(px(*rows as f32 * lh))
                    .bg(ui.accent);
                over.push(bar.into_any_element());
            }
            for (side, left) in [
                (Side::Left, columns.of(Pane::Result).0 - STRIP),
                (Side::Right, columns.of(Pane::Right).0 - STRIP),
            ] {
                if panes.model.blocks[index].offers(side) && top > -lh {
                    let buttons = self
                        .buttons(index, side, ui, window, cx)
                        .left(px(left))
                        .top(px(top))
                        .h(px(lh));
                    over.push(buttons.into_any_element());
                }
            }
        }
        layer
            .font_family(theme::ui_font())
            .children(over)
            .into_any_element()
    }

    /// The arrow that takes a side of a block and the cross that leaves it out; the arrow is next to the result.
    fn buttons(
        &self,
        index: usize,
        side: Side,
        ui: UiColors,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let id = index * 2 + usize::from(side == Side::Right);
        let button = |name: &'static str| {
            div()
                .id((name, id))
                .flex_none()
                .size(px(BUTTON))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .cursor_pointer()
        };
        let (glyph, tip, action): (_, _, &dyn Action) = match side {
            Side::Left => (
                IconName::ChevronRight,
                tr("Accept the Change on the Left"),
                &AcceptLeftChange,
            ),
            Side::Right => (
                IconName::ChevronLeft,
                tr("Accept the Change on the Right"),
                &AcceptRightChange,
            ),
        };
        let keys = ui::shortcut_in(action, &self.focus_handle, window, cx);
        let take = button("merge-take")
            .bg(UiColors::tint(ui.accent, 0.14))
            .hover(move |button| button.bg(UiColors::tint(ui.accent, 0.26)))
            .tooltip(ui::tooltip(tip, keys))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.take(index, side, cx)))
            .child(icon(glyph, ui.accent_text).size(px(13.)));
        let leave = button("merge-ignore")
            .hover(move |button| button.bg(ui.hover))
            .tooltip(ui::tooltip(tr("Ignore"), None))
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.leave_out(index, side, cx)),
            )
            .child(icon(IconName::Close, ui.text_muted).size(px(13.)));
        let (one, other) = match side {
            Side::Left => (leave, take),
            Side::Right => (take, leave),
        };
        div()
            .absolute()
            .w(px(STRIP))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(1.))
            .block_mouse_except_scroll()
            .child(one)
            .child(other)
    }
}

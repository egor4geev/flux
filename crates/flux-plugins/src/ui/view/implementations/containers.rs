use flux_plugin::api::ui::{Element, ElementKind};

use gpui::prelude::*;
use gpui::{AnyElement, Context, SharedString, Window, div, px};

use crate::base::components as ui;
use crate::base::theme::{Theme, UiColors};
use crate::ui::view::{Parent, PluginView, ROW_INSET, Walk, own_axis_only};

/// The toolbar: a row of buttons under the title.
const TOOLBAR_HEIGHT: f32 = 34.;

/// Between the items of a toolbar: a dropdown, a checkbox and a button don't touch.
const TOOLBAR_GAP: f32 = 6.;

/// Between the blocks of a column, as the paragraphs of the Notifications window and the chat.
const BLOCK_GAP: f32 = 10.;

/// Between the items of a row; a row that doesn't fit wraps, its lines this far apart.
const ROW_GAP: f32 = 8.;

const ROW_LINE_GAP: f32 = 6.;

/// A board's column (a column holding a tree of cards, in a row): a lane under its cards.
const LANE_PADDING: f32 = 6.;

impl PluginView {
    /// A column, a row or a toolbar with its children.
    pub(in crate::ui::view) fn render_container(
        &self,
        walk: &mut Walk,
        element: &Element,
        index: usize,
        parent: Parent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let holds_tree = self.fills(index);
        let id = element.id.as_str();
        match &element.kind {
            // A column of cards in a row is a board's lane: a tinted surface under its heading and
            // cards, as the columns of Tracker's board.
            ElementKind::Column if parent == Parent::Row && self.has_cards(index) => div()
                .w_full()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap(px(LANE_PADDING))
                .pt(px(LANE_PADDING + 2.))
                .rounded(px(ui::RADIUS_LG))
                .bg(UiColors::tint(ui.foreground, 0.035))
                .children(self.render_children(walk, element, Parent::Column, window, cx))
                .into_any_element(),
            ElementKind::Column => div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(BLOCK_GAP))
                .when(holds_tree, |column| column.flex_1().min_h_0())
                .children(self.render_children(walk, element, Parent::Column, window, cx))
                .into_any_element(),
            // A row of trees (a board's columns, each a heading and a tree) takes the height left,
            // and its children stretch down it: each tree scrolls by itself.
            // A row of columns of cards (a board) keeps each column readable and scrolls sideways
            // when the tab is too narrow for all of them — by a sideways swipe or Shift+wheel: a
            // scroll down over the board goes to its lanes.
            ElementKind::Row if self.has_cards(index) => div()
                .id(SharedString::from(format!("plugin-row-{id}")))
                .w_full()
                .min_w_0()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(ROW_GAP + 2.))
                .px(px(ROW_INSET))
                .pb(px(ROW_INSET))
                .overflow_x_scroll()
                .map(own_axis_only)
                .children(self.render_children(walk, element, Parent::Row, window, cx))
                .into_any_element(),
            ElementKind::Row => div()
                .w_full()
                .min_w_0()
                .flex()
                .gap(px(ROW_GAP))
                // Without an alignment a flex row stretches its children (taffy's default).
                .map(|row| match holds_tree {
                    true => row.flex_1().min_h_0(),
                    // Buttons that don't fit go on the next line rather than off the edge.
                    false => row.items_center().flex_wrap().gap_y(px(ROW_LINE_GAP)),
                })
                .children(self.render_children(walk, element, Parent::Row, window, cx))
                .into_any_element(),
            ElementKind::Toolbar => div()
                .flex_none()
                .w_full()
                .h(px(TOOLBAR_HEIGHT))
                .px(px(ROW_INSET))
                .flex()
                .items_center()
                .gap(px(TOOLBAR_GAP))
                .children(self.render_children(walk, element, Parent::Row, window, cx))
                .into_any_element(),
            _ => div().into_any_element(),
        }
    }
}

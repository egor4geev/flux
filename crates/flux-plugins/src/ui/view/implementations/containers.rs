use flux_plugin::api::ui::{Element, ElementKind, Look};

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
pub(in crate::ui::view) const BLOCK_GAP: f32 = 10.;

/// The same in a part with distances of its own: a name over its field. The lines of a text — a name
/// and what it means — have none.
const PART_GAP: f32 = 6.;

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
        if let Some(part) = self.render_part(walk, element, index, parent, window, cx) {
            return part;
        }
        let ui = Theme::ui(cx);
        let holds_tree = self.fills(index);
        let (column, line) = (parent.column(), parent.row());
        // Sides and pages stand side by side, each with its own distances.
        let whole = self.holds_whole(element);
        let of_texts = of_texts(element, walk.elements);
        let cards = self.of_cards(element);
        let id = element.id.as_str();
        match &element.kind {
            // A column of cards in a row is a board's lane: a tinted surface under its heading and
            // cards, as the columns of Tracker's board.
            ElementKind::Column if parent.is_row() && self.has_cards(index) => div()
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
                .gap(px(match column {
                    _ if whole => 0.,
                    Parent::Block if of_texts => 0.,
                    Parent::Block => PART_GAP,
                    _ => BLOCK_GAP,
                }))
                .when(holds_tree, |column| column.flex_1().min_h_0())
                .children(self.render_children(walk, element, column, window, cx))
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
                .gap(px(if whole { 0. } else { ROW_GAP }))
                // Without an alignment a flex row stretches its children (taffy's default).
                .map(|row| match holds_tree {
                    true => row.flex_1().min_h_0(),
                    // Buttons that don't fit go on the next line rather than off the edge.
                    false => row
                        .when(!cards, |row| row.items_center())
                        .flex_wrap()
                        .gap_y(px(ROW_LINE_GAP))
                        .when(parent == Parent::Middle, |row| row.justify_center()),
                })
                .children(self.render_children(walk, element, line, window, cx))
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
    /// Cards stand side by side in the row: they are of one height.
    fn of_cards(&self, row: &Element) -> bool {
        row.children.iter().any(|&child| {
            matches!(
                self.look(child as usize),
                Some(Look::Card | Look::ChosenCard)
            )
        })
    }
}

/// The column holds texts only: a name and what it means.
fn of_texts(column: &Element, elements: &[Element]) -> bool {
    column.children.iter().all(|&child| {
        let child = elements.get(child as usize);
        child.is_some_and(|child| matches!(child.kind, ElementKind::Text(_)))
    })
}

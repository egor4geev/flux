use flux_plugin::api::ui::{Element, ElementKind, Look};

use gpui::prelude::*;
use gpui::{AnyElement, Context, SharedString, Window, div, px};

use crate::base::components as ui;
use crate::base::theme::{Theme, UiColors};
use crate::ui::view::{MENU_PADDING, Parent, PluginView, ROW_INSET, Walk, own_axis_only};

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
        let holds_tree = self.fills(index);
        let beside_avatar = self.starts_with_small_avatar(element, walk.elements);
        let column = parent.column();
        // The words beside a picture stand at it: no insets of their own.
        let line = match beside_avatar {
            true => Parent::Line,
            false => parent.row(),
        };
        // Sides and pages stand side by side, each with its own distances.
        let whole = self.holds_whole(element);
        let of_texts = of_texts(element, walk.elements);
        let cards = self.of_cards(element);
        match &element.kind {
            ElementKind::Column if parent.is_row() && self.has_cards(index) => {
                self.render_lane(walk, element, window, cx)
            }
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
            ElementKind::Row if self.has_cards(index) => {
                self.render_lanes(walk, element, window, cx)
            }
            ElementKind::Row => div()
                .w_full()
                .min_w_0()
                .flex()
                .gap(px(if whole { 0. } else { ROW_GAP }))
                .when(beside_avatar, |row| row.items_start())
                // A page's state and what there is to do keep away from its title.
                .when(
                    parent == Parent::Block && self.starts_with(element, Look::Status),
                    |row| row.mt(px(10.)),
                )
                // A menu without a frame lines up with the texts by its words.
                .when(self.starts_with(element, Look::Menu), |row| {
                    row.ml(px(-MENU_PADDING)).mb(px(8.))
                })
                // Without an alignment a flex row stretches its children (taffy's default).
                .map(|row| match holds_tree {
                    true => row.flex_1().min_h_0(),
                    // Buttons that don't fit go on the next line rather than off the edge.
                    false => row
                        .when(!cards && !beside_avatar, |row| row.items_center())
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

    /// A column of cards in a row is a board's lane: a tinted surface under its heading and
    /// cards, as the columns of Tracker's board.
    fn render_lane(
        &self,
        walk: &mut Walk,
        element: &Element,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        div()
            .w_full()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(LANE_PADDING))
            .pt(px(LANE_PADDING + 2.))
            .rounded(px(ui::RADIUS_LG))
            .bg(match self.of_tickets(element) {
                // Tickets have the color of the tab: their lane is a little of an island.
                true => ui.island.opacity(0.72),
                false => UiColors::tint(ui.foreground, 0.035),
            })
            .children(self.render_children(walk, element, Parent::Column, window, cx))
            .into_any_element()
    }

    /// A row of columns of cards (a board) keeps each column readable and scrolls sideways
    /// when the tab is too narrow for all of them — by a sideways swipe or Shift+wheel: a
    /// scroll down over the board goes to its lanes.
    fn render_lanes(
        &self,
        walk: &mut Walk,
        element: &Element,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = element.id.as_str();
        div()
            .id(SharedString::from(format!("plugin-row-{id}")))
            .w_full()
            .min_w_0()
            .flex_1()
            .min_h_0()
            .flex()
            .map(|lanes| match self.to_the_edges() {
                // Under the tab's strip: at the distances of its own.
                true => lanes.gap(px(9.)).pt(px(12.)).px(px(14.)).pb(px(14.)),
                false => lanes
                    .gap(px(ROW_GAP + 2.))
                    .px(px(ROW_INSET))
                    .pb(px(ROW_INSET)),
            })
            .overflow_x_scroll()
            .map(own_axis_only)
            .children(self.render_children(walk, element, Parent::Row, window, cx))
            .into_any_element()
    }

    /// A person's words beside their picture: an avatar of a width of its own (API 0.12) stays at
    /// the first line.
    fn starts_with_small_avatar(&self, row: &Element, elements: &[Element]) -> bool {
        row.children.first().is_some_and(|&child| {
            let child = child as usize;
            self.style_width(child).is_some()
                && elements
                    .get(child)
                    .is_some_and(|child| matches!(child.kind, ElementKind::Avatar(_)))
        })
    }

    fn starts_with(&self, row: &Element, look: Look) -> bool {
        let first = row.children.first();
        first.is_some_and(|&child| self.look(child as usize) == Some(look))
    }

    /// A lane of tickets: its tree is of `Look::Wrapped`.
    fn of_tickets(&self, lane: &Element) -> bool {
        lane.children
            .iter()
            .any(|&child| self.look(child as usize) == Some(Look::Wrapped))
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

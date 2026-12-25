//! The round corners at the bottom of a plugin's window. A clip in gpui is a rectangle: what colors
//! its room down to the edge rounds the corners it touches itself.

use flux_plugin::api::ui::{Element, ElementKind};
use gpui::{App, Corners, Pixels, px};

use crate::base::components::{RADIUS_LG, RADIUS_XL};
use crate::base::settings::{self, UiStyle};
use crate::model::view::MAX_DEPTH;
use crate::ui::view::{Chrome, PluginView};

impl PluginView {
    /// The corners of the element `index` that are the window's own, inside its border.
    pub(in crate::ui::view) fn window_corners(&self, index: usize, cx: &App) -> Corners<Pixels> {
        let islands = settings::ui_style(cx) == UiStyle::Islands;
        let radius = match self.chrome {
            Chrome::Window => RADIUS_XL - 1.,
            Chrome::Island | Chrome::Left | Chrome::Tab if islands => RADIUS_LG - 1.,
            _ => return Corners::default(),
        };
        let elements = self.view.as_ref().map_or(&[][..], |view| &view.elements);
        let hidden = |child: usize| self.trailing_pane_hidden(child);
        let (left, right) = touched_visible(elements, index, &hidden);
        let round = |touched: bool| px(if touched { radius } else { 0. });
        Corners {
            bottom_left: round(left),
            bottom_right: round(right),
            ..Corners::default()
        }
    }
}

/// Which corners at the bottom of the window the element `index` is in: the left one, the right
/// one. In a row the first and the last touch the sides, in a column only the last is at the bottom.
#[cfg(test)]
fn touched(elements: &[Element], index: usize) -> (bool, bool) {
    touched_visible(elements, index, &|_| false)
}

fn touched_visible(
    elements: &[Element],
    index: usize,
    hidden: &dyn Fn(usize) -> bool,
) -> (bool, bool) {
    let (mut left, mut right) = (true, true);
    let mut at = index;
    // As deep as a view is drawn: one with a cycle in it stays harmless.
    for _ in 0..=MAX_DEPTH {
        if at == 0 {
            return (left, right);
        }
        let own = at as u32;
        let Some(parent) = elements
            .iter()
            .position(|element| element.children.contains(&own))
        else {
            break;
        };
        let element = &elements[parent];
        let first = element.children.first() == Some(&own);
        let last_visible = element
            .children
            .iter()
            .rev()
            .find(|&&child| !hidden(child as usize))
            .copied();
        let last = last_visible == Some(own);
        match element.kind {
            ElementKind::Row => (left, right) = (left && first, right && last),
            _ if !last => break,
            _ => {}
        }
        at = parent;
    }
    (false, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(kind: ElementKind, children: &[u32]) -> Element {
        Element {
            kind,
            children: children.to_vec(),
            id: String::new(),
        }
    }

    /// A window: a list, a page and a side in a row; under them a footer when `footer`.
    fn sides(footer: bool) -> Vec<Element> {
        let root = if footer { vec![1, 5] } else { vec![1] };
        vec![
            element(ElementKind::Column, &root),
            element(ElementKind::Row, &[2, 3, 4]),
            element(ElementKind::Column, &[]),
            element(ElementKind::Column, &[]),
            element(ElementKind::Column, &[]),
            element(ElementKind::Row, &[]),
        ]
    }

    #[test]
    fn the_root_is_in_both_corners() {
        assert_eq!(touched(&sides(false), 0), (true, true));
    }

    #[test]
    fn the_sides_of_a_row_are_in_a_corner_each() {
        let view = sides(false);
        assert_eq!(touched(&view, 2), (true, false));
        assert_eq!(touched(&view, 3), (false, false));
        assert_eq!(touched(&view, 4), (false, true));
    }

    #[test]
    fn what_stands_over_a_footer_is_in_none() {
        let view = sides(true);
        assert!((1..5).all(|index| touched(&view, index) == (false, false)));
        assert_eq!(touched(&view, 5), (true, true));
    }

    #[test]
    fn a_cycle_ends() {
        let view = vec![
            element(ElementKind::Column, &[]),
            element(ElementKind::Column, &[2]),
            element(ElementKind::Column, &[1]),
        ];
        assert_eq!(touched(&view, 1), (false, false));
    }
}

//! Where a menu and its child menus go, and moving between items.

use gpui::prelude::*;
use gpui::{AnyElement, Bounds, Pixels, Point, anchored, deferred, point, px};

use crate::popup;
use crate::ui::context_menu::{Item, MENU_PADDING};

/// A submenu sits this far from its menu.
const SUBMENU_GAP: f32 = 2.;

/// A menu's place over the window: at `position`, shifted inward near the window's edges.
pub(in crate::ui::context_menu) fn place(
    position: Point<Pixels>,
    view: impl IntoElement,
) -> AnyElement {
    deferred(
        anchored()
            .position(position)
            .snap_to_window_with_margin(px(popup::WINDOW_MARGIN))
            .child(view),
    )
    .with_priority(1)
    .into_any_element()
}

/// The next (`forward`) or previous selectable item after `from`, around the end.
pub(in crate::ui::context_menu) fn step(
    items: &[Item],
    from: Option<usize>,
    forward: bool,
) -> Option<usize> {
    let selectable: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.selectable())
        .map(|(index, _)| index)
        .collect();
    if forward {
        selectable
            .iter()
            .find(|&&index| from.is_none_or(|from| index > from))
            .or(selectable.first())
            .copied()
    } else {
        selectable
            .iter()
            .rev()
            .find(|&&index| from.is_none_or(|from| index < from))
            .or(selectable.last())
            .copied()
    }
}

/// Where a child menu `width` wide goes: to the right of the menu, level with its item (its first
/// item on the same line); to the left when the right side has no room in a window `window_width`
/// wide.
pub(in crate::ui::context_menu) fn child_origin(
    panel: Bounds<Pixels>,
    item: Bounds<Pixels>,
    width: Pixels,
    window_width: Pixels,
) -> Point<Pixels> {
    let y = item.top() - px(MENU_PADDING) - px(1.);
    let right = panel.right() + px(SUBMENU_GAP);
    let left = panel.left() - px(SUBMENU_GAP) - width;
    let margin = px(popup::WINDOW_MARGIN);
    let x = if right + width + margin <= window_width || left < margin {
        right
    } else {
        left
    };
    point(x, y)
}

/// What ↵ runs: the selected item; nothing is selected — the first one, in a menu that asks for it.
pub(in crate::ui::context_menu) fn to_run(
    items: &[Item],
    selected: Option<usize>,
    first: bool,
) -> Option<usize> {
    selected.or_else(|| step(items, None, true).filter(|_| first))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::context_menu::Cancel;
    use gpui::SharedString;

    fn entries(labels: &[Option<&str>]) -> Vec<Item> {
        labels
            .iter()
            .map(|label| match label {
                Some(label) => Item::Entry {
                    label: SharedString::from(label.to_string()),
                    action: Box::new(Cancel),
                    enabled: !label.starts_with('-'),
                    checked: None,
                    icon: None,
                    danger: false,
                },
                None => Item::Separator,
            })
            .collect()
    }

    #[test]
    fn arrows_skip_separators_and_unavailable_items_around_the_end() {
        let items = entries(&[Some("a"), None, Some("-b"), Some("c")]);
        assert_eq!(step(&items, None, true), Some(0));
        assert_eq!(step(&items, Some(0), true), Some(3));
        assert_eq!(step(&items, Some(3), true), Some(0));
        assert_eq!(step(&items, Some(0), false), Some(3));
        assert_eq!(step(&items, None, false), Some(3));
    }

    #[test]
    fn a_child_menu_goes_right_unless_the_window_ends() {
        let panel = Bounds::new(point(px(100.), px(50.)), gpui::size(px(250.), px(300.)));
        let item = Bounds::new(point(px(105.), px(120.)), gpui::size(px(240.), px(28.)));
        // The child's first row is level with the item: above it are the padding and the border.
        let top = px(120. - MENU_PADDING - 1.);
        let right = child_origin(panel, item, px(240.), px(1200.));
        assert_eq!(right, point(px(352.), top));
        // No room on the right: to the left of the menu.
        let far = Bounds::new(point(px(300.), px(50.)), gpui::size(px(250.), px(300.)));
        let left = child_origin(far, item, px(240.), px(560.));
        assert_eq!(left, point(px(300. - 2. - 240.), top));
        // No room on either side: right, the window shifts it in.
        let narrow = Bounds::new(point(px(20.), px(50.)), gpui::size(px(250.), px(300.)));
        assert_eq!(
            child_origin(narrow, item, px(240.), px(400.)).x,
            px(20. + 250. + 2.)
        );
    }

    #[test]
    fn enter_runs_the_first_item_only_where_the_menu_asks_for_it() {
        let items = entries(&[Some("-a"), Some("b"), Some("c")]);
        assert_eq!(to_run(&items, None, false), None);
        assert_eq!(to_run(&items, None, true), Some(1));
        assert_eq!(to_run(&items, Some(2), true), Some(2));
        assert_eq!(to_run(&[], None, true), None);
    }
}

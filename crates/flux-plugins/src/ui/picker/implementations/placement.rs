use std::collections::HashSet;

use flux_plugin::api::picker::{PickerAnchor, PickerSpec};
use gpui::{App, Bounds, Corner, Pixels, Point, SharedString, Window, WindowId, point, px};

use crate::PluginStore;
use crate::ui::picker::StatusItemBounds;

pub(in crate::ui::picker) const MENU_ROW_HEIGHT: f32 = 30.;

/// Between the anchor (a status bar item, an element) and the popup.
const ANCHOR_GAP: f32 = 6.;

/// A popup keeps this far from the window's edges (the status bar under the last element).
const WINDOW_MARGIN: f32 = 36.;

/// A dropdown opens above its element when it doesn't fit below and there is more room above.
fn opens_above(needed: f32, below: f32, above: f32) -> bool {
    needed > below && above > below
}

/// The status bar drew the plugins' items `keys` ((plugin, item)) at `bounds`.
pub(crate) fn record_status_items(
    keys: &[(SharedString, SharedString)],
    bounds: &[Bounds<Pixels>],
    window: &Window,
    cx: &mut App,
) {
    if !cx.has_global::<StatusItemBounds>() {
        cx.set_global(StatusItemBounds::default());
    }
    let window = window.window_handle().window_id();
    let mut map = cx.global::<StatusItemBounds>().0.borrow_mut();
    map.retain(|(owner, _, _), _| *owner != window);
    for ((plugin, item), bounds) in keys.iter().zip(bounds) {
        map.insert((window, plugin.clone(), item.clone()), *bounds);
    }
}

fn status_item_bounds(
    window: WindowId,
    plugin: &str,
    item: &str,
    cx: &App,
) -> Option<Bounds<Pixels>> {
    let map = cx.try_global::<StatusItemBounds>()?.0.borrow();
    map.iter()
        .find(|((owner, owner_plugin, owner_item), _)| {
            *owner == window && owner_plugin == plugin && owner_item == item
        })
        .map(|(_, bounds)| *bounds)
}

/// About how tall a picker of these items opens: a dropdown under an element that doesn't fit
/// below it opens above.
pub fn needed_height(spec: &PickerSpec) -> f32 {
    let groups = spec
        .items
        .iter()
        .filter_map(|item| item.group.as_deref())
        .collect::<HashSet<_>>()
        .len();
    let rows = (spec.items.len() + groups).max(1);
    match spec.searchable {
        true => {
            crate::base::picker::HEADER_HEIGHT
                + rows.min(crate::base::picker::MAX_VISIBLE_ROWS) as f32
                    * crate::base::picker::ROW_HEIGHT
                + 2. * crate::base::picker::LIST_INSET
                + crate::base::picker::FOOTER_HEIGHT
        }
        false => rows as f32 * MENU_ROW_HEIGHT + 2. * crate::base::picker::LIST_INSET,
    }
}

/// Where a picker opens: none — under the title bar. Under an element near the window's bottom
/// (a button at the bottom of the left island) a picker that wouldn't fit below opens above it.
pub fn anchor_point(
    store: &PluginStore,
    plugin: &str,
    anchor: &PickerAnchor,
    needed: f32,
    window: &Window,
    cx: &App,
) -> Option<(Point<Pixels>, Corner)> {
    match anchor {
        PickerAnchor::Window => None,
        // Above the item, from its left edge, as JetBrains' status bar popups.
        PickerAnchor::StatusItem(item) => {
            let bounds = status_item_bounds(window.window_handle().window_id(), plugin, item, cx)?;
            Some((
                point(bounds.left(), bounds.top() - px(ANCHOR_GAP)),
                Corner::BottomLeft,
            ))
        }
        // Under the element, from its left edge, as a dropdown.
        PickerAnchor::Element((tool, element)) => {
            let tool = store
                .tool_windows()
                .iter()
                .find(|known| known.plugin == plugin && known.id == *tool)?;
            let bounds = tool.view.read(cx).element_bounds(element)?;
            let height = f32::from(window.viewport_size().height);
            let below = height - f32::from(bounds.bottom()) - ANCHOR_GAP - WINDOW_MARGIN;
            let above = f32::from(bounds.top()) - ANCHOR_GAP - WINDOW_MARGIN;
            Some(match opens_above(needed, below, above) {
                true => (
                    point(bounds.left(), bounds.top() - px(ANCHOR_GAP)),
                    Corner::BottomLeft,
                ),
                false => (
                    point(bounds.left(), bounds.bottom() + px(ANCHOR_GAP)),
                    Corner::TopLeft,
                ),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropdown_near_the_bottom_opens_above() {
        // The left island's last button: 80 px below it, 700 above.
        assert!(opens_above(300., 80., 700.));
        // Room below: under the element, as a dropdown.
        assert!(!opens_above(300., 400., 700.));
        // Neither fits: the larger side.
        assert!(!opens_above(900., 500., 400.));
    }
}

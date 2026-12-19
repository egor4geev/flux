use std::collections::HashSet;

use flux_plugin::api::events::Event;
use flux_plugin::api::picker::{PickerAnchor, PickerItem, PickerSpec};
use gpui::{
    App, Bounds, Context, Corner, Pixels, Point, SharedString, Window, WindowId, point, px,
};

use crate::base::picker::Picker;
use crate::plugins::ui::picker::{PluginPicker, StatusItemBounds};
use crate::workspace::Workspace;

pub(in crate::plugins::ui::picker) const MENU_ROW_HEIGHT: f32 = 30.;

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

/// Opens a plugin's picker (closing its previous one).
pub(crate) fn open(
    workspace: &mut Workspace,
    plugin: &str,
    id: u64,
    spec: &PickerSpec,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    // A picker open now (this plugin's or another's) gives way, answered as dismissed — reopening
    // the same kind of popup would only close it.
    if workspace.modal_is::<Picker<PluginPicker>>() {
        workspace.dismiss_modal(window, cx);
    }
    let needed = needed_height(spec);
    let anchor = anchor_point(workspace, plugin, &spec.anchor, needed, window, cx);
    let delegate = PluginPicker::new(workspace.plugins.downgrade(), plugin, id, spec);
    workspace.toggle_modal(window, cx, |window, cx| Picker::new(delegate, window, cx));
    let opened = workspace
        .modal_view::<Picker<PluginPicker>>()
        .filter(|picker| picker.read(cx).delegate.is(plugin, id));
    let Some(picker) = opened else {
        // A dialog is open: popups don't open behind it.
        workspace
            .plugins
            .read(cx)
            .send_to(plugin, Event::PickerChosen((id, None)));
        return;
    };
    cx.observe_release(&picker, |_, picker, cx| picker.delegate.answer(None, cx))
        .detach();
    match anchor {
        Some((point, corner)) => workspace.anchor_modal_at(point, corner),
        // The status item or the element isn't drawn yet — the plugin showed its window in the
        // same call: the picker waits unseen until a frame has drawn it, then shows under it.
        None if spec.anchor != PickerAnchor::Window => {
            picker.update(cx, |picker, _| picker.delegate.placing = true);
            anchor_later(
                plugin.to_string(),
                spec.anchor.clone(),
                needed,
                picker.entity_id(),
                ANCHOR_FRAMES,
                window,
                cx,
            )
        }
        None => {}
    }
}

/// How many frames a picker waits for its status item or element to be drawn.
const ANCHOR_FRAMES: usize = 4;

/// Places the open picker `picker` under its anchor once a frame has drawn the anchor, and shows
/// it — at the window's top when the anchor never came; gpui runs a next frame's callbacks before
/// drawing it, so the first try may come too early.
#[allow(clippy::too_many_arguments)]
fn anchor_later(
    plugin: String,
    anchor: PickerAnchor,
    needed: f32,
    picker: gpui::EntityId,
    tries: usize,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    cx.on_next_frame(window, move |workspace, window, cx| {
        let Some(open) = workspace
            .modal_view::<Picker<PluginPicker>>()
            .filter(|open| open.entity_id() == picker)
        else {
            return;
        };
        let place = anchor_point(workspace, &plugin, &anchor, needed, window, cx);
        if place.is_none() && tries > 1 {
            return anchor_later(plugin, anchor, needed, picker, tries - 1, window, cx);
        }
        if let Some((point, corner)) = place {
            workspace.anchor_modal_at(point, corner);
        }
        open.update(cx, |open, cx| {
            open.delegate.placing = false;
            cx.notify();
        });
        cx.notify();
    });
}

/// New items of a plugin's open picker; `loading` — it still looks.
pub(crate) fn update(
    workspace: &mut Workspace,
    plugin: &str,
    id: u64,
    items: &[PickerItem],
    loading: bool,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let _ = window;
    let Some(picker) = workspace.modal_view::<Picker<PluginPicker>>() else {
        return;
    };
    picker.update(cx, |picker, cx| {
        if !picker.delegate.is(plugin, id) {
            return;
        }
        let query = picker.query(cx);
        picker.delegate.set_items(items.to_vec(), loading, &query);
        picker.select_first(cx);
    });
}

/// Closes a plugin's picker without a choice.
pub(crate) fn close(
    workspace: &mut Workspace,
    plugin: &str,
    id: u64,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let open = workspace
        .modal_view::<Picker<PluginPicker>>()
        .is_some_and(|picker| picker.read(cx).delegate.is(plugin, id));
    if open {
        workspace.dismiss_modal(window, cx);
    }
}

/// The plugin stopped (it failed, was turned off, restarts): its open picker closes — a choice
/// would go nowhere.
pub(crate) fn plugin_stopped(
    workspace: &mut Workspace,
    plugin: &str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let open = workspace
        .modal_view::<Picker<PluginPicker>>()
        .is_some_and(|picker| picker.read(cx).delegate.plugin == plugin);
    if open {
        workspace.dismiss_modal(window, cx);
    }
}

/// About how tall a picker of these items opens: a dropdown under an element that doesn't fit
/// below it opens above.
fn needed_height(spec: &PickerSpec) -> f32 {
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
fn anchor_point(
    workspace: &Workspace,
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
            let store = workspace.plugins.read(cx);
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

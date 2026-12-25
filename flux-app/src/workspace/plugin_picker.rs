use crate::base::picker::Picker;
use crate::plugins::picker::{PluginPicker, anchor_point, needed_height};
use crate::workspace::Workspace;
use flux_plugin::api::events::Event;
use flux_plugin::api::picker::{PickerAnchor, PickerItem, PickerSpec};
use gpui::{Context, Entity, Window};
/// The plugin's picker that is open: as the overlay window, or over the plugin's window or page of
/// Settings.
fn shown(workspace: &Workspace) -> Option<Entity<Picker<PluginPicker>>> {
    workspace.over_view().or_else(|| workspace.modal_view())
}

fn dismiss(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    match workspace.over_view::<Picker<PluginPicker>>() {
        Some(_) => workspace.dismiss_over(window, cx),
        None => workspace.dismiss_modal(window, cx),
    }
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
    if shown(workspace).is_some() {
        dismiss(workspace, window, cx);
    }
    let needed = needed_height(spec);
    let anchor = anchor_point(
        workspace.plugins.read(cx),
        plugin,
        &spec.anchor,
        needed,
        window,
        cx,
    );
    let delegate = PluginPicker::new(workspace.plugins.downgrade(), plugin, id, spec);
    workspace.open_plugin_popup(window, cx, |window, cx| Picker::new(delegate, window, cx));
    let opened = shown(workspace).filter(|picker| picker.read(cx).delegate.is(plugin, id));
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
            picker.update(cx, |picker, _| picker.delegate.set_placing(true));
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
        let Some(open) = shown(workspace).filter(|open| open.entity_id() == picker) else {
            return;
        };
        let place = anchor_point(
            workspace.plugins.read(cx),
            &plugin,
            &anchor,
            needed,
            window,
            cx,
        );
        if place.is_none() && tries > 1 {
            return anchor_later(plugin, anchor, needed, picker, tries - 1, window, cx);
        }
        if let Some((point, corner)) = place {
            workspace.anchor_modal_at(point, corner);
        }
        open.update(cx, |open, cx| {
            open.delegate.set_placing(false);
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
    let Some(picker) = shown(workspace) else {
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
    let open = shown(workspace).is_some_and(|picker| picker.read(cx).delegate.is(plugin, id));
    if open {
        dismiss(workspace, window, cx);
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
    let open = shown(workspace).is_some_and(|picker| picker.read(cx).delegate.belongs_to(plugin));
    if open {
        dismiss(workspace, window, cx);
    }
}

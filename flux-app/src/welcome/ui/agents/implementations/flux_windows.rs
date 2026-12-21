use gpui::{App, WindowHandle};

use crate::workspace::Workspace;

/// The Flux window in front (or the last one opened, when none is in front: a scenario).
pub(in crate::welcome::ui) fn front_workspace(cx: &App) -> Option<WindowHandle<Workspace>> {
    cx.window_stack()
        .unwrap_or_default()
        .into_iter()
        .find_map(|window| window.downcast::<Workspace>())
        .or_else(|| {
            cx.windows()
                .into_iter()
                .rev()
                .find_map(|window| window.downcast::<Workspace>())
        })
}

/// Every Flux window refreshes its agents and default factory so chats work without a restart.
pub(in crate::welcome::ui::agents) fn check_every_window(cx: &mut App) {
    for window in cx.windows() {
        if let Some(handle) = window.downcast::<Workspace>() {
            handle
                .update(cx, |workspace, _, cx| {
                    workspace.claude.update(cx, |store, cx| {
                        store.refresh_default_factory(cx);
                        store.check(cx);
                    })
                })
                .ok();
        }
    }
}

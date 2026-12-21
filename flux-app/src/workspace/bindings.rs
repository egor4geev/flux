//! Window-specific effects installed before the first workspace opens.
use crate::workspace::Workspace;
use gpui::{App, Context, SharedString};

fn show_zoom(message: SharedString, cx: &mut App) {
    // A scenario's window never comes in front: the last one opened.
    let front = cx
        .active_window()
        .or_else(|| cx.windows().last().copied())
        .and_then(|handle| handle.downcast::<Workspace>());

    cx.defer(move |cx| {
        if let Some(handle) = front {
            handle
                .update(cx, |workspace, _, cx| workspace.show_message(message, cx))
                .ok();
        }
    });
}

pub(crate) fn init_zoom(cx: &mut App) {
    crate::base::ui_scale::init(show_zoom, cx);
}

pub(crate) fn init_guard(cx: &mut App) {
    let guard = crate::base::region_guard::init(cx);
    cx.observe_new(move |_: &mut Workspace, _, cx: &mut Context<Workspace>| {
        cx.observe(&guard, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&guard, |workspace, _, event, cx| {
            crate::agents::region_status::on_event(workspace, event, cx)
        })
        .detach();
    })
    .detach();
}

pub(crate) fn init_contributions(cx: &mut App) {
    crate::base::contributions::init(crate::plugins::bundled::plugins(), cx);
    crate::base::links::init(
        |window, cx| {
            Some(
                window
                    .root::<Workspace>()
                    .flatten()?
                    .read(cx)
                    .plugins
                    .entity_id(),
            )
        },
        cx,
    );
}

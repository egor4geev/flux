use flux_plugin::api::events::Event;
use futures::channel::oneshot;
use gpui::Context;

use crate::git::branch_dialogs::Done;
use crate::plugins::services::git::{Operation, Waiting};
use crate::workspace::Workspace;

pub(in crate::plugins::services::git) fn git_done(
    workspace: &Workspace,
    plugin: &str,
    id: u64,
    result: Result<(), String>,
    cx: &mut Context<Workspace>,
) {
    workspace
        .plugins
        .read(cx)
        .send_to(plugin, Event::GitDone((id, result)));
}

pub(in crate::plugins::services::git) fn waiting(
    workspace: &Workspace,
    plugin: &str,
    operation: Operation,
    cx: &mut Context<Workspace>,
) -> Waiting {
    let Operation { id, quiet } = operation;
    let (sender, receiver) = oneshot::channel::<Result<(), String>>();
    let plugins = workspace.plugins.downgrade();
    let plugin = plugin.to_string();
    cx.spawn(async move |_, cx| {
        let result = receiver
            .await
            .unwrap_or_else(|_| Err("The operation ended without a result".into()));
        plugins
            .update(cx, |store, _| {
                store.send_to(&plugin, Event::GitDone((id, result)))
            })
            .ok();
    })
    .detach();
    Waiting {
        done: Done::new(sender, quiet),
    }
}

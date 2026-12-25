//! Window-level language server actions, popup opening, log viewing, and `settings.json`
//! configuration.

use std::fs;

use gpui::prelude::*;
use gpui::{Action, App, Context, Corner, Div, Window, point, px};

use super::Workspace;
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::settings;
use crate::editor::actions::{ConfigureServer, RestartServer, ShowServerLog, StopServer};
use crate::editor::lsp::settings as lsp_settings;
use crate::editor::lsp::status::{ANCHOR_GAP, ServersPopup, ShowServers, WIDTH, log_path};
use crate::editor::lsp::{Restart, RestartStopped, ServerKey};
use crate::i18n::trf;

/// Registers the app-level `ConfigureServer` action handler (and scenario hook).
pub(crate) fn init_lsp_settings(cx: &mut App) {
    cx.on_action(|action: &ConfigureServer, cx| {
        let Some(window) = Workspace::workspace_window(cx) else {
            return;
        };
        let name = action.name.clone();
        // The action arrives while its window is being updated: the window is updated after.
        cx.defer(move |cx| {
            window
                .update(cx, |workspace, window, cx| {
                    workspace.configure_lsp_server(&name, window, cx)
                })
                .ok();
        });
    });
    // Scenarios can't click "Configure…": `FLUX_SCENARIO_CONFIGURE=<server>` does it a moment
    // after the window opens.
    #[cfg(feature = "scenario")]
    if let Ok(name) = std::env::var("FLUX_SCENARIO_CONFIGURE") {
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1500))
                .await;
            cx.update(|cx| cx.dispatch_action(&ConfigureServer { name }))
                .ok();
        })
        .detach();
    }
}

/// Window-level language server actions: Restart, RestartStopped, ShowServers, RestartServer,
/// StopServer, ShowServerLog.
pub(super) fn lsp_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|workspace, _: &ShowServers, window, cx| {
        toggle_servers_popup(workspace, window, cx)
    }))
    .on_action(cx.listener(|workspace, action: &RestartServer, _, cx| {
        let key = action.0.clone();
        workspace
            .lsp
            .update(cx, |store, cx| store.restart_key(&key, cx))
    }))
    .on_action(cx.listener(|workspace, action: &StopServer, _, cx| {
        let key = action.0.clone();
        workspace
            .lsp
            .update(cx, |store, cx| store.stop_key(&key, cx))
    }))
    .on_action(
        cx.listener(|workspace, action: &ShowServerLog, window, cx| {
            show_server_log(workspace, &action.0, window, cx)
        }),
    )
    .on_action(cx.listener(|workspace, _: &RestartStopped, _, cx| {
        workspace
            .lsp
            .update(cx, |store, cx| store.restart_failed(cx))
    }))
    .on_action(cx.listener(|workspace, _: &Restart, _, cx| {
        let editor = workspace.active_editor();
        workspace.lsp.update(cx, |store, cx| match &editor {
            Some(editor) => store.restart(editor, cx),
            None => store.restart_all(cx),
        });
    }))
}

impl Workspace {
    /// What a language server tells. One that has stopped gets no card while the file in front
    /// says so itself ([`stopped_strip`](crate::editor::lsp::stopped_strip)).
    pub(super) fn on_server_notice(&mut self, notice: Notification, cx: &mut Context<Self>) {
        let said = notice.offers(&[RestartStopped::name_for_type()])
            && self
                .active_editor()
                .is_some_and(|editor| self.lsp.read(cx).stopped_server(&editor, cx).is_some());
        self.notify(if said { notice.quiet() } else { notice }, cx)
    }
}

fn toggle_servers_popup(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let store = workspace.lsp.clone();
    let anchor = store.read(cx).status_bounds();
    workspace.toggle_modal(window, cx, move |window, cx| {
        ServersPopup::new(store, window, cx)
    });
    match anchor {
        Some(item) => workspace.anchor_modal_at(
            point(item.left(), item.top() - px(ANCHOR_GAP)),
            Corner::BottomLeft,
        ),
        None => workspace.anchor_modal(crate::base::popup::window_middle(window, WIDTH)),
    }
}

/// Writes the server's log to a file and opens it in a tab, read-only, at its end.
fn show_server_log(
    workspace: &mut Workspace,
    key: &ServerKey,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(text) = workspace.lsp.read(cx).log_text(key) else {
        return;
    };
    let path = log_path(&std::env::temp_dir(), key);
    let written = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&path, &text));
    if let Err(err) = written {
        let notification = Notification::error(trf("Couldn't save the log of {0}", &[&key.name()]))
            .body(err.to_string())
            .group(NotificationGroup::LanguageServers);
        workspace.notify(notification, cx);
        return;
    }
    // The tab knows the file by its real path (`/private/var/…` for the temporary `/var/…`).
    let path = flux_platform::path_style::canonicalize(&path).unwrap_or(path);
    let opened = path.clone();
    workspace.open_and(path, true, window, cx, move |workspace, cx| {
        let Some(editor) = workspace.active_editor() else {
            return;
        };
        editor.update(cx, |editor, cx| {
            if editor.document().path() != Some(opened.as_path()) {
                return;
            }
            // A tab opened before shows the log of then: the file is outside the project, nothing
            // watches it.
            editor.set_read_only(false);
            editor.reload(&text, cx);
            editor.set_read_only(true);
            let end = editor.document().text().len_chars();
            editor.select_range(end..end, cx);
        });
    });
}

impl Workspace {
    /// "Configure…" of `server`: opens `settings.json` in a tab at the server's key, adding a
    /// stub when missing and the file has no unsaved edits.
    pub(crate) fn configure_lsp_server(
        &mut self,
        server: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = settings::file_path(cx) else {
            return Workspace::open_settings_file(self, None, window, cx);
        };
        let tab = self.editors(cx).into_iter().find(|editor| {
            editor
                .read(cx)
                .document()
                .path()
                .is_some_and(|open| lsp_settings::same_file(open, &path))
        });
        let edited = tab
            .as_ref()
            .is_some_and(|editor| editor.read(cx).document().is_modified());
        if !edited
            && settings::file_error(cx).is_none()
            && settings::lsp_server(server, cx).is_none()
        {
            settings::update_lsp(cx, |lsp| {
                lsp.insert(server.to_string(), lsp_settings::stub(server));
            });
            // The tab shows the key at once (the file watcher would bring it a moment later).
            if let (Some(editor), Ok(text)) = (&tab, std::fs::read_to_string(&path)) {
                editor.update(cx, |editor, cx| editor.reload(&text, cx));
            }
        }
        let text = match &tab {
            Some(editor) => editor.read(cx).document().text().to_string(),
            None => std::fs::read_to_string(&path).unwrap_or_default(),
        };
        let place = lsp_settings::find_key(&text, &["lsp", server])
            .or_else(|| lsp_settings::find_key(&text, &["lsp"]));
        Workspace::open_settings_file(self, place, window, cx);
    }
}

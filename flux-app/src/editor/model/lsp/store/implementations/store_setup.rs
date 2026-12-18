//! Setting up the store: where the servers live, the window's actions.

use std::ffi::OsString;
use std::path::PathBuf;

use flux_lsp::install;
use gpui::{App, Context, Div, InteractiveElement, actions};

use crate::editor::lsp::status;
use crate::workspace::Workspace;

actions!(
    language_server,
    [
        Restart,
        /// The stopped servers, and those that failed to install, start again (a notification's
        /// "Restart").
        RestartStopped
    ]
);

pub fn init(_cx: &mut App) {
    if let Some(dir) = servers_dir_for(
        std::env::var_os("FLUX_SERVERS_DIR"),
        flux_platform::paths::home().map(std::ffi::OsString::from),
    ) {
        install::set_dir(dir);
    }
}

/// Where Flux installs language servers: `FLUX_SERVERS_DIR` (another directory, for checks),
/// otherwise next to the recent projects in Application Support.
fn servers_dir_for(explicit: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    if let Some(dir) = explicit.filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    Some(flux_platform::paths::support_dir_in(std::path::Path::new(&home?)).join("servers"))
}

/// The language server actions of a window: "Restart" (from the command palette, wherever the
/// focus is) restarts the server of the active document, or all of them without one; the servers'
/// popup and its actions ([`crate::editor::lsp::status`]).
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    let root = status::workspace_actions(root, cx);
    root.on_action(cx.listener(|workspace, _: &RestartStopped, _, cx| {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_live_in_application_support_unless_told_otherwise() {
        let home = Some(OsString::from("/Users/me"));
        assert_eq!(
            servers_dir_for(None, home.clone()),
            Some(crate::base::settings::support_file("/Users/me", "servers"))
        );
        assert_eq!(
            servers_dir_for(Some("/tmp/servers".into()), home.clone()),
            Some(PathBuf::from("/tmp/servers"))
        );
        assert_eq!(
            servers_dir_for(Some("".into()), home),
            Some(crate::base::settings::support_file("/Users/me", "servers"))
        );
        assert_eq!(servers_dir_for(None, None), None);
    }
}

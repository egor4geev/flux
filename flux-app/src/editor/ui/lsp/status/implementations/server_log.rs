//! A server's log file.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{Context, Window};

use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::editor::lsp::ServerKey;
use crate::i18n::trf;
use crate::workspace::Workspace;

// --- The log ---

/// Writes the server's log to a file and opens it in a tab, read-only, at its end.
pub(in crate::editor::ui::lsp::status) fn show_log(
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
        let notification = Notification::error(trf("Couldn't save the log of {0}", &[&key.name]))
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
            if editor.document.path() != Some(opened.as_path()) {
                return;
            }
            // A tab opened before shows the log of then: the file is outside the project, nothing
            // watches it.
            editor.read_only = false;
            editor.reload(&text, cx);
            editor.read_only = true;
            let end = editor.document.text().len_chars();
            editor.select_range(end..end, cx);
        });
    });
}

/// `<temp>/flux-lsp-logs/<server> (<project>).log`.
pub(in crate::editor::ui::lsp::status) fn log_path(temp: &Path, key: &ServerKey) -> PathBuf {
    let clean = |text: &str| -> String {
        text.chars()
            // On Windows `\` too: the project's path must not make folders of the name.
            .map(|c| {
                if flux_platform::PathStyle::NATIVE.is_separator(c) || c == ':' {
                    '-'
                } else {
                    c
                }
            })
            .collect()
    };
    let project = key
        .root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = if project.is_empty() {
        format!("{}.log", clean(&key.name))
    } else {
        format!("{} ({}).log", clean(&key.name), clean(&project))
    };
    temp.join("flux-lsp-logs").join(name)
}

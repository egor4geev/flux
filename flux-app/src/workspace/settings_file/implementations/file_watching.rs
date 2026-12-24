//! Watching the settings file and applying it when it changes, or telling what is wrong.

use std::path::{Path, PathBuf};
use std::time::Duration;

use flux_fs::watch::{FsChange, Watcher};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{App, actions};

use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::settings::{self, FileError, Reload, Settings};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;
use crate::workspace::settings_file::{Watching, workspace_windows};

actions!(
    settings,
    [
        /// `settings.json` in a tab of the window (the caret where it broke, if it is broken).
        OpenSettingsFile
    ]
);

/// A burst of events (Flux writes a temporary file and renames it) is read once, this much after
/// the first of them.
const SETTLE: Duration = Duration::from_millis(120);

pub fn init(cx: &mut App) {
    cx.on_action(|_: &OpenSettingsFile, cx| {
        // The action arrives while its window is being updated: the window is updated after.
        let Some(window) = Workspace::workspace_window(cx) else {
            return;
        };
        cx.defer(move |cx| {
            window
                .update(cx, |workspace, window, cx| {
                    workspace.open_settings_file(None, window, cx)
                })
                .ok();
        });
    });
    watch(cx);
    // A file broken before Flux started: told once the windows are open.
    if let Some(error) = settings::file_error(cx) {
        cx.defer(move |cx| tell_error(&error, cx));
    }
}

/// Watches the folder of the file (FSEvents; the file itself is replaced on every write).
fn watch(cx: &mut App) {
    let Some(path) = settings::file_path(cx).map(|path| absolute(&path)) else {
        return;
    };
    let Some(dir) = path.parent().map(Path::to_path_buf) else {
        return;
    };
    // Nothing was ever saved: the folder may not be there yet.
    std::fs::create_dir_all(&dir).ok();
    let (sender, mut changes) = mpsc::unbounded::<()>();
    let file = path.clone();
    let watcher = Watcher::new(&dir, move |change| {
        let ours = match change {
            FsChange::Paths(paths) => paths.contains(&file),
            FsChange::Rescan => true,
        };
        if ours {
            sender.unbounded_send(()).ok();
        }
    })
    .inspect_err(|err| eprintln!("flux: can't watch {}: {err}", path.display()))
    .ok();
    let task = cx.spawn(async move |cx| {
        while changes.next().await.is_some() {
            cx.background_executor().timer(SETTLE).await;
            while changes.try_recv().is_ok() {}
            if cx.update(file_changed).is_err() {
                break;
            }
        }
    });
    cx.set_global(Watching {
        _watcher: watcher,
        _task: task,
    });
}

fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The file changed on disk: the settings are read again and what changed is applied; an open tab
/// of the file takes the new text (unless it has unsaved edits).
fn file_changed(cx: &mut App) {
    match settings::reload(cx) {
        Reload::Unchanged => {}
        Reload::Changed { old, fixed } => {
            apply(&old, cx);
            if fixed {
                for window in workspace_windows(cx) {
                    window
                        .update(cx, |workspace, _, cx| {
                            workspace.dismiss_notifications(&[OPEN_SETTINGS_FILE], cx)
                        })
                        .ok();
                }
            }
        }
        Reload::Invalid { error, new } => {
            if new {
                tell_error(&error, cx);
            }
        }
    }
    if let Some(path) = settings::file_path(cx) {
        for window in workspace_windows(cx) {
            window
                .update(cx, |workspace, _, cx| {
                    workspace.sync_documents(Some(vec![path.clone()]), cx)
                })
                .ok();
        }
    }
}

/// The name of [`OpenSettingsFile`]: its notification goes once the file is fixed.
const OPEN_SETTINGS_FILE: &str = "settings::OpenSettingsFile";

/// Puts in use what changed against `old` and needs more than reading: the theme, the file icons,
/// the look and the scale of the windows, the interface language; then every window redraws.
fn apply(old: &Settings, cx: &mut App) {
    let before = &old.appearance;
    let now = settings::appearance(cx);
    if before.theme != now.theme
        || before.sync_with_os != now.sync_with_os
        || before.light_theme != now.light_theme
        || before.dark_theme != now.dark_theme
        || before.ui_style != now.ui_style
        || before.accent != now.accent
        || before.syntax != now.syntax
    {
        crate::base::theme::apply(cx);
    }
    if before.ui_style != now.ui_style {
        for window in cx.windows() {
            window
                .update(cx, |_, window, cx| {
                    crate::base::components::apply_window_style(window, cx)
                })
                .ok();
        }
    }
    if before.icon_theme != now.icon_theme {
        crate::base::icon_themes::apply(cx);
    }
    if (before.ui_scale - now.ui_scale).abs() > f32::EPSILON {
        crate::base::ui_scale::set(now.ui_scale, cx);
    }
    if before.density != now.density
        || before.ui_font != now.ui_font
        || before.code_font != now.code_font
        || before.code_size != now.code_size
    {
        crate::base::theme::apply_fonts(cx);
    }
    if before.language != now.language {
        crate::frame::appearance_settings::apply_language(cx);
    }
    if before.animations != now.animations {
        crate::base::motion::apply(cx);
    }
    cx.refresh_windows();
}

/// "Couldn't read settings.json" in the active window (the first one, when none is active).
fn tell_error(error: &FileError, cx: &mut App) {
    let Some(window) = Workspace::workspace_window(cx) else {
        return;
    };
    let message = if error.message == settings::NOT_AN_OBJECT {
        tr("The settings must be a JSON object").to_string()
    } else {
        error.message.clone()
    };
    let place = if error.line > 0 {
        trf(
            "{0} — line {1}, column {2}.",
            // The parser says column 0 at the very start of a line (the end of the file).
            &[&message, &error.line, &error.column.max(1)],
        )
    } else {
        format!("{message}.")
    };
    let notification = Notification::error(tr("Couldn't read settings.json"))
        .body(format!(
            "{place} {}",
            tr("Flux keeps the settings it has and won't write the file until it's fixed.")
        ))
        .action(tr("Open settings.json"), OpenSettingsFile)
        .group(NotificationGroup::General);
    window
        .update(cx, |workspace, _, cx| workspace.notify(notification, cx))
        .ok();
}

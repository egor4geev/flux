use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use flux_plugin::catalog::{self, IndexEntry};
use flux_plugin::install::Candidate;
use futures::StreamExt;
use futures::channel::mpsc::unbounded;
use gpui::{
    AnyWindowHandle, App, AppContext as _, AsyncApp, AsyncWindowContext, SharedString, Task,
    WeakEntity, Window,
};

use crate::base::dialog::Dialog;
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::i18n::{tr, trf};
use crate::plugins::manager::{self, INSTALL};
use crate::plugins::ui::catalog::{Catalog, InstallProgress, Step, peek, progress, updates};
use crate::workspace::Workspace;

// --- Installing ---

/// Installs (or updates) a plugin of the catalog: download, checksum, the question about its
/// permissions, install; then a notification. Does nothing while the same plugin is being
/// installed.
pub fn install(
    entry: IndexEntry,
    workspace: WeakEntity<Workspace>,
    window: &mut Window,
    cx: &mut App,
) {
    let id = SharedString::from(entry.id.clone());
    let progress = {
        let catalog = cx.default_global::<Catalog>();
        if catalog.installs.contains_key(&id) {
            return;
        }
        let progress = InstallProgress::default();
        catalog.installs.insert(id.clone(), progress.clone());
        progress
    };
    cx.refresh_windows();
    window
        .spawn(cx, async move |cx| {
            let updating = workspace
                .read_with(cx, |workspace, cx| {
                    workspace.plugins.read(cx).plugin(&entry.id).is_some()
                })
                .unwrap_or(false);
            let result = run_install(&entry, &progress, &workspace, cx).await;
            cx.update(|_, cx| {
                cx.default_global::<Catalog>().installs.remove(&id);
                cx.refresh_windows();
            })
            .ok();
            match result {
                Ok(true) => {
                    let title = if updating {
                        trf("“{0}” is updated to {1}", &[&entry.name, &entry.version])
                    } else {
                        trf("“{0}” {1} is installed", &[&entry.name, &entry.version])
                    };
                    workspace
                        .update(cx, |workspace, cx| {
                            workspace.notify(
                                Notification::success(title)
                                    .group(NotificationGroup::Plugins)
                                    .transient(),
                                cx,
                            );
                            // Nothing left to update: the card offering updates goes.
                            let left = peek(cx).is_some_and(|index| {
                                !updates(workspace.plugins.read(cx), &index).is_empty()
                            });
                            if !left {
                                workspace
                                    .dismiss_notifications(&["plugin_updates::UpdatePlugins"], cx);
                            }
                        })
                        .ok();
                }
                Ok(false) => {}
                Err(reason) => {
                    Dialog::warning(trf("Couldn't install “{0}”", &[&entry.name]))
                        .message(reason)
                        .primary(tr("OK"))
                        .show_async(cx)
                        .await;
                }
            }
        })
        .detach();
}

/// Cancels the download of a plugin being installed.
pub fn cancel(id: &str, cx: &mut App) {
    if let Some(progress) = progress(id, cx) {
        progress.cancel();
    }
}

/// The install itself; `Ok(false)` — cancelled or declined.
async fn run_install(
    entry: &IndexEntry,
    progress: &InstallProgress,
    workspace: &WeakEntity<Workspace>,
    cx: &mut AsyncWindowContext,
) -> Result<bool, String> {
    let Some(candidate) = download_and_inspect(entry, progress, cx).await? else {
        return Ok(false);
    };
    // A new plugin is asked about; an update only when it asks for more than the installed one.
    let permissions = workspace
        .read_with(cx, |workspace, cx| {
            workspace
                .plugins
                .read(cx)
                .plugin(&entry.id)
                .map(|plugin| plugin.entry.manifest.permissions.clone())
        })
        .map_err(|_| tr("The window is closed").to_string())?;
    if permissions.as_ref() != Some(&candidate.entry.manifest.permissions)
        && manager::install_question(&candidate).show_async(cx).await != Some(INSTALL)
    {
        return Ok(false);
    }
    workspace
        .update(cx, |workspace, cx| {
            workspace
                .plugins
                .update(cx, |store, cx| store.install(candidate, cx))
        })
        .map_err(|_| tr("The window is closed").to_string())??;
    Ok(true)
}

/// Downloads the package of `entry` (its progress in `progress`, the windows redraw as it goes),
/// checks it and reads the plugin in it: the candidate to install, or `None` when the download was
/// cancelled.
async fn download_and_inspect(
    entry: &IndexEntry,
    progress: &InstallProgress,
    cx: &mut AsyncApp,
) -> Result<Option<Candidate>, String> {
    let (sender, mut steps) = unbounded::<Step>();
    {
        let entry = entry.clone();
        let progress = progress.clone();
        cx.background_spawn(async move {
            let mut last = Instant::now();
            let result = catalog::download(&entry, &progress.cancel, &mut |done, total| {
                progress.done.store(done, Ordering::Relaxed);
                progress.total.store(total, Ordering::Relaxed);
                if last.elapsed() >= Duration::from_millis(100) {
                    last = Instant::now();
                    let _ = sender.unbounded_send(Step::Progress);
                }
            });
            let _ = sender.unbounded_send(Step::Done(result));
        })
        .detach();
    }
    let mut archive = None;
    while let Some(step) = steps.next().await {
        match step {
            Step::Progress => {
                cx.update(|cx| cx.refresh_windows()).ok();
            }
            Step::Done(result) => {
                archive = Some(result);
                break;
            }
        }
    }
    let archive = match archive.unwrap_or_else(|| Err("The download stopped".into())) {
        Err(reason) if reason == catalog::CANCELLED => return Ok(None),
        other => other?,
    };
    progress.installing.store(true, Ordering::Relaxed);
    cx.update(|cx| cx.refresh_windows()).ok();
    let candidate = cx
        .background_spawn(async move { flux_plugin::install::inspect(&archive) })
        .await?;
    let manifest = &candidate.entry.manifest;
    if manifest.id != entry.id || manifest.version != entry.version {
        return Err(trf(
            "The package holds “{0}” {1}, not the plugin the catalog describes",
            &[&manifest.id, &manifest.version],
        ));
    }
    if let Some(problem) = &candidate.entry.problem {
        return Err(problem.clone());
    }
    Ok(Some(candidate))
}

/// Installs a plugin of the catalog without a window's store (part 10.7: the welcome guide, the
/// only window on the first launch): the download with its progress in [`progress`], the checksum,
/// the question about its permissions — only when it asks for any, in `window` — the install into
/// the plugins folder, turned on; then every window finds it
/// ([`crate::plugins::changed_everywhere`]). Gives `Ok(true)` once installed, `Ok(false)` when
/// cancelled, declined, or the same plugin is being installed already.
pub fn install_quietly(
    entry: IndexEntry,
    window: Option<AnyWindowHandle>,
    cx: &mut App,
) -> Task<Result<bool, SharedString>> {
    let id = SharedString::from(entry.id.clone());
    let progress = {
        let catalog = cx.default_global::<Catalog>();
        if catalog.installs.contains_key(&id) {
            return Task::ready(Ok(false));
        }
        let progress = InstallProgress::default();
        catalog.installs.insert(id.clone(), progress.clone());
        progress
    };
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        let result = run_quiet_install(&entry, &progress, window, cx).await;
        cx.update(|cx| {
            cx.default_global::<Catalog>().installs.remove(&id);
            cx.refresh_windows();
        })
        .ok();
        result.map_err(SharedString::from)
    })
}

async fn run_quiet_install(
    entry: &IndexEntry,
    progress: &InstallProgress,
    window: Option<AnyWindowHandle>,
    cx: &mut AsyncApp,
) -> Result<bool, String> {
    let Some(candidate) = download_and_inspect(entry, progress, cx).await? else {
        return Ok(false);
    };
    // Languages and themes ask for nothing; a plugin that asks for permissions is asked about.
    if !candidate.entry.manifest.permissions.is_empty() {
        let window = window.ok_or_else(|| tr("The window is closed").to_string())?;
        let answer = window
            .update(cx, |_, window, cx| {
                manager::install_question(&candidate).show(window, cx)
            })
            .map_err(|_| tr("The window is closed").to_string())?
            .await;
        if answer != Some(INSTALL) {
            return Ok(false);
        }
    }
    let id = candidate.entry.id().to_string();
    // Copying the files is off the UI thread; the windows learn of the plugin after.
    cx.background_spawn(async move { flux_plugin::install::install(candidate) })
        .await?;
    cx.update(|cx| {
        crate::base::settings::set_plugin_enabled(&id, true, cx);
        crate::plugins::changed_everywhere(cx);
    })
    .map_err(|err| err.to_string())?;
    Ok(true)
}

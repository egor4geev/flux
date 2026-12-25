use flux_plugin::catalog::IndexEntry;
use gpui::{
    AnyWindowHandle, App, AppContext as _, AsyncApp, AsyncWindowContext, SharedString, Task,
    WeakEntity, Window,
};

use crate::PluginStore;
use crate::base::dialog::Dialog;
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::i18n::{lang_code, tr, trf};
use crate::manager::{self, INSTALL};
use crate::model::catalog::{Catalog, InstallProgress, download_and_inspect, peek, updates};

// --- Installing ---

/// Installs (or updates) a plugin of the catalog: download, checksum, the question about its
/// permissions, install; then a notification. Does nothing while the same plugin is being
/// installed.
pub fn install(
    entry: IndexEntry,
    plugins: WeakEntity<PluginStore>,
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
            let updating = plugins
                .read_with(cx, |store, _| store.plugin(&entry.id).is_some())
                .unwrap_or(false);
            let result = run_install(&entry, &progress, &plugins, cx).await;
            cx.update(|_, cx| {
                cx.default_global::<Catalog>().installs.remove(&id);
                cx.refresh_windows();
            })
            .ok();
            let name = entry.translate(lang_code(), &entry.name);
            match result {
                Ok(true) => {
                    let title = if updating {
                        trf("“{0}” is updated to {1}", &[&name, &entry.version])
                    } else {
                        trf("“{0}” {1} is installed", &[&name, &entry.version])
                    };
                    plugins
                        .update(cx, |store, cx| {
                            let Some(center) = store.notification_center() else {
                                return;
                            };
                            let left =
                                peek(cx).is_some_and(|index| !updates(store, &index).is_empty());
                            center.update(cx, |center, cx| {
                                center.notify(
                                    Notification::success(title)
                                        .group(NotificationGroup::Plugins)
                                        .transient(),
                                    cx,
                                );
                                if !left {
                                    center.expire_where(
                                        |card| card.offers(&["plugin_updates::UpdatePlugins"]),
                                        cx,
                                    );
                                }
                            });
                        })
                        .ok();
                }
                Ok(false) => {}
                Err(reason) => {
                    Dialog::warning(trf("Couldn't install “{0}”", &[&name]))
                        .message(reason)
                        .primary(tr("OK"))
                        .show_async(cx)
                        .await;
                }
            }
        })
        .detach();
}

/// The install itself; `Ok(false)` — cancelled or declined.
async fn run_install(
    entry: &IndexEntry,
    progress: &InstallProgress,
    plugins: &WeakEntity<PluginStore>,
    cx: &mut AsyncWindowContext,
) -> Result<bool, String> {
    let Some(candidate) = download_and_inspect(entry, progress, cx).await? else {
        return Ok(false);
    };
    // A new plugin is asked about; an update only when it asks for more than the installed one.
    let permissions = plugins
        .read_with(cx, |store, _| {
            store
                .plugin(&entry.id)
                .map(|plugin| plugin.entry.manifest.permissions.clone())
        })
        .map_err(|_| tr("The window is closed").to_string())?;
    if permissions.as_ref() != Some(&candidate.entry.manifest.permissions)
        && manager::install_question(&candidate).show_async(cx).await != Some(INSTALL)
    {
        return Ok(false);
    }
    plugins
        .update(cx, |store, cx| store.install(candidate, cx))
        .map_err(|_| tr("The window is closed").to_string())??;
    Ok(true)
}

/// Installs a plugin of the catalog without a window's store (part 10.7: the welcome guide, the
/// only window on the first launch): the download with its progress in [`progress`], the checksum,
/// the question about its permissions — only when it asks for any, in `window` — the install into
/// the plugins folder, turned on; then every window finds it
/// ([`crate::changed_everywhere`]). Gives `Ok(true)` once installed, `Ok(false)` when
/// cancelled, declined, or the same plugin is being installed already.
///
/// [`progress`]: crate::model::catalog::progress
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
        crate::changed_everywhere(cx);
    })
    .map_err(|err| err.to_string())?;
    Ok(true)
}

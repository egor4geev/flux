use std::sync::Arc;

use flux_plugin::catalog::{self, Index, IndexEntry};
use flux_plugin::registry::PluginSource;
use gpui::{App, AppContext as _, SharedString, Task};

use crate::plugins::PluginStore;
use crate::plugins::ui::catalog::{Catalog, InstallProgress, Offer};

// --- The catalog of the process ---

/// The catalog's index: in memory, otherwise the disk cache (looked at once).
pub fn index(cx: &mut App) -> Option<Arc<Index>> {
    let catalog = cx.default_global::<Catalog>();
    if catalog.index.is_none() && !catalog.disk_checked {
        catalog.disk_checked = true;
        catalog.index = catalog::cached().map(Arc::new);
    }
    catalog.index.clone()
}

/// The index in memory, without looking at the disk (for drawing).
pub fn peek(cx: &App) -> Option<Arc<Index>> {
    cx.try_global::<Catalog>()
        .and_then(|catalog| catalog.index.clone())
}

pub fn is_loading(cx: &App) -> bool {
    cx.try_global::<Catalog>()
        .is_some_and(|catalog| catalog.loading)
}

/// Why the catalog couldn't be read the last time.
pub fn error(cx: &App) -> Option<SharedString> {
    cx.try_global::<Catalog>()
        .and_then(|catalog| catalog.error.clone())
}

/// The install of a plugin in progress.
pub fn progress(id: &str, cx: &App) -> Option<InstallProgress> {
    cx.try_global::<Catalog>()
        .and_then(|catalog| catalog.installs.get(id).cloned())
}

/// Reads the catalog in the background; the Marketplace, the updates and the suggestions follow.
/// The task gives the index, or why it couldn't be read.
pub fn fetch(cx: &mut App) -> Task<Result<Arc<Index>, SharedString>> {
    let url = catalog::index_url();
    {
        let catalog = cx.default_global::<Catalog>();
        catalog.loading = true;
    }
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        let result = cx
            .background_spawn(async move { catalog::fetch(&url) })
            .await
            .map(Arc::new)
            .map_err(SharedString::from);
        cx.update(|cx| {
            let catalog = cx.default_global::<Catalog>();
            catalog.loading = false;
            catalog.disk_checked = true;
            match &result {
                Ok(index) => {
                    catalog.index = Some(index.clone());
                    catalog.fresh = true;
                    catalog.error = None;
                }
                Err(error) => catalog.error = Some(error.clone()),
            }
            cx.refresh_windows();
        })
        .ok();
        result
    })
}

/// Reads the catalog once per run (the Marketplace opened, a file without a language).
pub fn ensure_fresh(cx: &mut App) {
    let catalog = cx.default_global::<Catalog>();
    if !catalog.fresh && !catalog.loading && catalog.error.is_none() {
        fetch(cx).detach();
    }
}

/// The installed plugin with this id: its version and where it comes from.
pub fn installed(store: &PluginStore, id: &str) -> Option<(String, PluginSource)> {
    store
        .plugin(id)
        .map(|plugin| (plugin.entry.manifest.version.clone(), plugin.source()))
}

pub fn offer(entry: &IndexEntry, store: &PluginStore) -> Offer {
    match installed(store, &entry.id) {
        Some((_, PluginSource::Dev)) => Offer::Development,
        Some((version, _)) if !entry.compatible() => Offer::Installed { version },
        Some((version, _)) if catalog::is_newer(&entry.version, &version) => {
            Offer::Update { from: version }
        }
        Some((version, _)) => Offer::Installed { version },
        None if !entry.compatible() => Offer::Incompatible,
        None => Offer::Install,
    }
}

/// The installed plugins (downloaded and bundled; not under development) the catalog has a newer
/// version of.
pub fn updates(store: &PluginStore, index: &Index) -> Vec<IndexEntry> {
    let installed: Vec<(String, String)> = store
        .plugins()
        .iter()
        .filter(|plugin| plugin.source() != PluginSource::Dev)
        .map(|plugin| {
            (
                plugin.id().to_string(),
                plugin.entry.manifest.version.clone(),
            )
        })
        .collect();
    catalog::updates(index, &installed)
        .into_iter()
        .cloned()
        .collect()
}

use std::sync::Arc;

use flux_plugin::catalog::{self, Category, Index, IndexEntry};
use flux_plugin::registry::PluginSource;
use gpui::{App, AppContext as _, SharedString, Task};

use crate::PluginStore;
use crate::model::catalog::{Catalog, InstallProgress, Offer, matches};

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

/// Whether the index was read from the network in this run, not only from the disk.
pub fn is_fresh(cx: &App) -> bool {
    cx.try_global::<Catalog>()
        .is_some_and(|catalog| catalog.fresh)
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

/// Filters the index by category and search text on the window thread.
pub(crate) fn filtered(index: &Index, category: Option<Category>, search: &str) -> Vec<IndexEntry> {
    let query = search.trim().to_lowercase();
    index
        .plugins
        .iter()
        .filter(|entry| category.is_none_or(|category| entry.categories.contains(&category)))
        .filter(|entry| query.is_empty() || matches(entry, &query))
        .cloned()
        .collect()
}

/// Keeps a visible selection or chooses the first result on the window thread.
pub(crate) fn keep_selection(selected: &mut Option<SharedString>, listed: &[IndexEntry]) {
    let kept = selected
        .as_ref()
        .is_some_and(|id| listed.iter().any(|entry| entry.id == id.as_ref()));
    if !kept {
        *selected = listed.first().map(|entry| entry.id.clone().into());
    }
}

/// Finds the next row in a nonempty result list on the window thread.
pub(crate) fn next_index(
    selected: Option<&SharedString>,
    listed: &[IndexEntry],
    step: isize,
) -> usize {
    let current = selected.and_then(|id| listed.iter().position(|entry| entry.id == id.as_ref()));
    match current {
        Some(index) => (index as isize + step).clamp(0, listed.len() as isize - 1) as usize,
        None => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::catalog::language_names;

    #[test]
    fn selection_follows_the_filtered_catalog() {
        let mut first: IndexEntry = serde_json::from_value(serde_json::json!({
            "id": "code", "name": "Code", "version": "1.0.0", "api": flux_plugin::API_VERSION,
            "manifest": "", "download": "", "sha256": "", "size": 0,
            "languages": [{"id":"rs","name":"Rust"}, {"id":"go","name":"Go"}]
        }))
        .unwrap();
        first.categories.push(Category::Languages);
        assert_eq!(language_names(&first), "Rust, Go");
        let mut second = first.clone();
        second.id = "other".into();
        second.categories.clear();
        let index = Index {
            plugins: vec![first, second],
            ..Index::default()
        };
        let all = filtered(&index, None, "");
        assert_eq!(all.len(), 2);
        let mut selected = Some(SharedString::from("other"));
        keep_selection(&mut selected, &all);
        assert_eq!(selected, Some("other".into()));
        assert_eq!(next_index(selected.as_ref(), &all, 1), 1);
        assert_eq!(next_index(selected.as_ref(), &all, -2), 0);
        let listed = filtered(&index, Some(Category::Languages), " RUST ");
        assert_eq!(listed.len(), 1);
        keep_selection(&mut selected, &listed);
        assert_eq!(selected, Some("code".into()));
        keep_selection(&mut selected, &filtered(&index, None, "missing"));
        assert!(selected.is_none());
    }
}

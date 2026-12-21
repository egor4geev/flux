use std::collections::HashSet;
use std::sync::atomic::AtomicBool;

use flux_plugin::catalog::{Category, IndexEntry};
use gpui::{App, AppContext as _, SharedString};

use crate::base::theme::{self, Theme};
use crate::plugins::catalog;
use crate::welcome::ui::appearance::CatalogThemes;

/// The catalog's plugins with themes this Flux runs (the index in memory).
pub(in crate::welcome::ui::appearance) fn catalog_theme_plugins(cx: &App) -> Vec<IndexEntry> {
    let Some(index) = catalog::peek(cx) else {
        return Vec::new();
    };
    index
        .plugins
        .iter()
        .filter(|entry| {
            entry.compatible()
                && !entry.themes.is_empty()
                && entry.categories.contains(&Category::Themes)
        })
        .cloned()
        .collect()
}

/// Reads the colors of the catalog's themes not installed yet from their packages, once per
/// process; the catalog is read first if it isn't yet.
pub(in crate::welcome::ui::appearance) fn read_catalog_themes(cx: &mut App) {
    if !cx
        .try_global::<CatalogThemes>()
        .is_some_and(|previews| previews.asked)
    {
        cx.default_global::<CatalogThemes>().asked = true;
        // The disk cache at once, the catalog itself in the background.
        catalog::index(cx);
        catalog::ensure_fresh(cx);
    }
    let installed: HashSet<SharedString> = theme::available(cx)
        .into_iter()
        .filter_map(|info| info.plugin)
        .collect();
    let started = cx
        .try_global::<CatalogThemes>()
        .map(|previews| previews.started.clone())
        .unwrap_or_default();
    let wanted: Vec<IndexEntry> = catalog_theme_plugins(cx)
        .into_iter()
        .filter(|entry| !installed.contains(entry.id.as_str()) && !started.contains(&entry.id))
        .collect();
    for entry in wanted {
        cx.default_global::<CatalogThemes>()
            .started
            .insert(entry.id.clone());
        let id = entry.id.clone();
        let read = cx.background_spawn(async move { package_themes(&entry) });
        cx.spawn(async move |cx| {
            let themes = read.await;
            cx.update(|cx| {
                if let Some(themes) = themes {
                    cx.default_global::<CatalogThemes>()
                        .themes
                        .insert(id, themes);
                    cx.refresh_windows();
                }
            })
            .ok();
        })
        .detach();
    }
}

/// The themes in the package of `entry`: downloaded into the catalog's cache (an install later
/// takes it from there), unpacked, read. Blocks: off the UI thread.
fn package_themes(entry: &IndexEntry) -> Option<Vec<Theme>> {
    let archive = flux_plugin::catalog::download(entry, &AtomicBool::new(false), &mut |_, _| {})
        .inspect_err(|err| log::info!("theme previews of {}: {err}", entry.id))
        .ok()?;
    let candidate = flux_plugin::install::inspect(&archive).ok()?;
    let plugin = &candidate.entry;
    Some(
        plugin
            .manifest
            .themes
            .iter()
            .filter_map(|spec| {
                let bytes = plugin.files.read(&spec.file)?;
                theme::parse_theme(std::str::from_utf8(&bytes).ok()?).ok()
            })
            .collect(),
    )
}

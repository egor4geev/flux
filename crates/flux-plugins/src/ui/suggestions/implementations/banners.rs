use std::path::Path;

use flux_plugin::catalog;
use gpui::{AnyElement, Context, Entity, Window};

use crate::PluginStore;
use crate::base::settings;
use crate::catalog as plugin_catalog;
use crate::editor::Editor;
use crate::ui::suggestions::{Content, SLOTS, Slot, Suggestion, draw};

/// The suggestion for a file: it has no language, the catalog has a compatible plugin for it, the
/// plugin isn't installed (an installed one turned off is the user's choice), and the kind of file
/// isn't ignored.
pub fn suggestion_for(
    path: &Path,
    plugins: &Entity<PluginStore>,
    cx: &mut gpui::App,
) -> Option<Suggestion> {
    if flux_syntax::language_for_path(path).is_some() {
        return None;
    }
    let Some(index) = plugin_catalog::index(cx) else {
        plugin_catalog::ensure_fresh(cx);
        return None;
    };
    let entry = catalog::suggest(&index, path)?;
    if plugins.read(cx).plugin(&entry.id).is_some() {
        return None;
    }
    let kind = catalog::suggestion_kind(entry, path)?;
    if settings::suggestion_ignored(&kind, cx) {
        return None;
    }
    let language = entry
        .language_for(path)
        .map_or_else(|| entry.name.clone(), |language| language.name.clone());
    Some(Suggestion {
        entry: entry.clone(),
        kind,
        language,
    })
}

/// The banner above `editor`, if its file has no language and the catalog has one for it — or one
/// that has just been dismissed, on its way out.
pub fn banner<W: 'static>(
    plugins: &Entity<PluginStore>,
    editor: &Entity<Editor>,
    window: &mut Window,
    cx: &mut Context<W>,
) -> Option<AnyElement> {
    let suggestion = editor
        .read(cx)
        .document()
        .path()
        .map(Path::to_path_buf)
        .and_then(|path| suggestion_for(&path, plugins, cx));
    // A scenario can't click the banner: `FLUX_SCENARIO_ACCEPT_SUGGESTION=1` installs the first
    // suggestion it shows.
    #[cfg(feature = "scenario")]
    if let Some(suggestion) = &suggestion {
        use std::sync::atomic::{AtomicBool, Ordering};
        static ACCEPTED: AtomicBool = AtomicBool::new(false);
        if std::env::var_os("FLUX_SCENARIO_ACCEPT_SUGGESTION").is_some()
            && !ACCEPTED.swap(true, Ordering::Relaxed)
        {
            let entry = suggestion.entry.clone();
            let store = plugins.downgrade();
            cx.defer_in(window, move |_, window, cx| {
                plugin_catalog::install(entry, store, window, cx)
            });
        }
    }
    let content = suggestion.map(|suggestion| Content::new(suggestion, cx));
    let store = plugins.downgrade();
    let frame = SLOTS.with_borrow_mut(|slots| {
        slots.retain(|slot| slot.store.upgrade().is_some());
        let slot = match slots
            .iter()
            .position(|slot| slot.store.entity_id() == store.entity_id())
        {
            Some(index) => &mut slots[index],
            None => {
                slots.push(Slot::new(store));
                slots.last_mut().expect("just pushed")
            }
        };
        slot.update(editor.entity_id(), content);
        slot.frame(window)
    })?;
    Some(draw(plugins.downgrade(), frame, cx))
}

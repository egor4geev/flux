use flux_plugin::catalog::IndexEntry;
use gpui::{App, Context, SharedString};

use crate::base::settings;
use crate::base::theme::{self, Appearance};
use crate::plugins::catalog;
use crate::welcome::ui::appearance::CatalogThemes;
use crate::welcome::ui::guide::WelcomeGuide;

/// Shows the theme: the chosen one, or — with Sync with OS — the one for its appearance.
pub(in crate::welcome::ui::appearance) fn choose(
    name: &str,
    appearance: Appearance,
    sync: bool,
    cx: &mut App,
) {
    if sync {
        theme::select_for(appearance, name, cx);
    } else {
        theme::select(name, cx);
    }
}

/// A catalog theme's card was clicked: its plugin is installed in the background, then the theme
/// shows (as the settings say at that moment: Sync with OS may have been turned on meanwhile).
pub(in crate::welcome::ui::appearance) fn install_and_choose(
    entry: &IndexEntry,
    name: SharedString,
    appearance: Appearance,
    window: gpui::AnyWindowHandle,
    cx: &mut Context<WelcomeGuide>,
) {
    if let Some(previews) = cx.try_global::<CatalogThemes>()
        && previews.failed.contains_key(&entry.id)
    {
        cx.default_global::<CatalogThemes>()
            .failed
            .remove(&entry.id);
    }
    let id = entry.id.clone();
    let install = catalog::install_quietly(entry.clone(), Some(window), cx);
    cx.spawn(async move |_, cx| {
        let result = install.await;
        cx.update(|cx| match result {
            Ok(true) => {
                let sync = settings::appearance(cx).sync_with_os;
                choose(&name, appearance, sync, cx);
            }
            Ok(false) => {}
            Err(reason) => {
                cx.default_global::<CatalogThemes>()
                    .failed
                    .insert(id, reason);
                cx.refresh_windows();
            }
        })
        .ok();
    })
    .detach();
}

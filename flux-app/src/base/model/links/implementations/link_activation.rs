//! Following a link: its target, a click, opening a web address.

use flux_plugin::api::events::Event;
use gpui::{App, Entity, EntityId};

use crate::base::model::links::{Link, REGISTRY, store_entity};
use crate::plugins::PluginStore;

/// The hub a link's events go to: the window's where it was clicked or hovered (`store`), when its
/// plugin set patterns there too, else the one that set the link's pattern.
pub(in crate::base::model::links) fn target(
    link: &Link,
    store: Option<EntityId>,
) -> Option<Entity<PluginStore>> {
    let here = store.filter(|store| {
        REGISTRY.with_borrow(|registry| {
            registry
                .patterns
                .iter()
                .any(|pattern| pattern.store == *store && pattern.plugin == link.plugin)
        })
    });
    here.and_then(store_entity)
        .or_else(|| store_entity(link.store))
}

/// A click on a link: `link-activated` to its plugin in the window `store` (where it was clicked).
pub(crate) fn activate(link: &Link, store: Option<EntityId>, cx: &mut App) {
    #[cfg(feature = "scenario")]
    println!("LINK {} {} {}", link.plugin, link.pattern, link.text);
    if let Some(target) = target(link, store) {
        target.read(cx).send_to(
            &link.plugin,
            Event::LinkActivated((link.pattern.clone(), link.text.clone())),
        );
    }
}

/// Opens a web link of Markdown in the browser — in a scenario with `FLUX_SCENARIO_OPEN_URL`, a
/// line in that file instead (the author's browser stays alone).
pub(crate) fn open_url(url: &str, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if let Some(file) = std::env::var_os("FLUX_SCENARIO_OPEN_URL") {
        use std::io::Write as _;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
        {
            let _ = writeln!(file, "{url}");
        }
        return;
    }
    cx.open_url(url);
}

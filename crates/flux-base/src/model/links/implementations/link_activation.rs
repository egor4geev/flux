//! Following a link: its target, a click, opening a web address.

use flux_plugin::api::events::Event;
use gpui::{App, EntityId};

use crate::model::links::LinkSink;
use crate::model::links::{Link, REGISTRY, store_entity};

/// The hub a link's events go to: the window's where it was clicked or hovered (`store`), when its
/// plugin set patterns there too, else the one that set the link's pattern.
pub(in crate::model::links) fn target(
    link: &Link,
    store: Option<EntityId>,
) -> Option<std::rc::Rc<LinkSink>> {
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
pub fn activate(link: &Link, store: Option<EntityId>, cx: &mut App) {
    #[cfg(feature = "scenario")]
    println!("LINK {} {} {}", link.plugin, link.pattern, link.text);
    if let Some(target) = target(link, store) {
        (target.send)(
            &link.plugin,
            Event::LinkActivated((link.pattern.clone(), link.text.clone())),
            cx,
        );
    }
}

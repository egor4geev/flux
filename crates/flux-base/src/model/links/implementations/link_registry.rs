//! The link patterns plugins register, per window, and finding them in a text.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use flux_plugin::api::links::LinkPattern;
use gpui::{App, Entity, EntityId};
use regex::Regex;

use crate::model::links::LinkSink;
use crate::model::links::{Link, Pattern, Registry};
use flux_plugin::api::events::Event;

thread_local! {
    pub(in crate::model::links) static REGISTRY: RefCell<Registry> = RefCell::new(Registry::default());
}

/// `links.set-patterns`: replaces the plugin's patterns in the workspace's window; an error names
/// a regex that doesn't compile (the old patterns stay then).
pub fn set_patterns<T: 'static>(
    hub: &Entity<T>,
    send: fn(&T, &str, Event),
    plugin: &str,
    patterns: &[LinkPattern],
    cx: &mut App,
) -> Result<(), String> {
    let store = hub.downgrade();
    let store_id = store.entity_id();
    let mut compiled = Vec::with_capacity(patterns.len());
    for pattern in patterns {
        let regex = Regex::new(&pattern.regex).map_err(|err| {
            format!(
                "links.set-patterns: the pattern \"{}\" doesn't compile: {err}",
                pattern.id
            )
        })?;
        compiled.push(Rc::new(Pattern {
            store: store_id,
            plugin: Arc::from(plugin),
            id: pattern.id.clone(),
            regex,
            tooltip: pattern.tooltip,
        }));
    }
    REGISTRY.with_borrow_mut(|registry| {
        // Closed windows' hubs and patterns go now.
        registry.stores.retain(|_, sink| sink.hub.is_upgradable());
        let stores = &registry.stores;
        registry.patterns.retain(|known| {
            stores.contains_key(&known.store)
                && !(known.store == store_id && &*known.plugin == plugin)
        });
        registry.patterns.extend(compiled);
        registry.stores.insert(
            store_id,
            Rc::new(LinkSink {
                hub: store.clone().into(),
                send: Rc::new(move |plugin, event, cx| {
                    if let Some(hub) = store.upgrade() {
                        send(hub.read(cx), plugin, event);
                    }
                }),
            }),
        );
    });
    cx.refresh_windows();
    Ok(())
}

/// A plugin stopped in a window: its patterns go there, and its tooltips won't come.
pub fn forget(store: EntityId, plugin: &str, cx: &mut App) {
    let removed = REGISTRY.with_borrow_mut(|registry| {
        let before = registry.patterns.len();
        registry
            .patterns
            .retain(|pattern| !(pattern.store == store && &*pattern.plugin == plugin));
        before != registry.patterns.len()
    });
    if removed {
        cx.refresh_windows();
    }
}

/// `links.describe`: the plugin's tooltip for the hovered link `request`.
pub fn describe(plugin: &str, request: u64, markdown: Option<String>, cx: &mut App) {
    let answer = REGISTRY.with_borrow_mut(|registry| {
        let mine = registry
            .waiting
            .get(&request)
            .is_some_and(|(owner, _)| &**owner == plugin);
        mine.then(|| registry.waiting.remove(&request))
            .flatten()
            .map(|(_, answer)| answer)
    });
    if let Some(answer) = answer {
        answer(markdown.filter(|text| !text.trim().is_empty()), cx);
    }
}

/// The links in `text` by the patterns of the window's hub `store` (none — every window's, the
/// same ones once): by their start, without overlaps (an earlier or longer one wins).
pub fn find(store: Option<EntityId>, text: &str) -> Vec<Link> {
    if text.is_empty() {
        return Vec::new();
    }
    let patterns: Vec<Rc<Pattern>> = REGISTRY.with_borrow(|registry| {
        // A closed window's patterns are left out.
        registry
            .patterns
            .iter()
            .filter(|pattern| {
                registry
                    .stores
                    .get(&pattern.store)
                    .is_some_and(|sink| sink.hub.is_upgradable())
            })
            .cloned()
            .collect()
    });
    find_in(&patterns, store, text)
}

fn find_in(patterns: &[Rc<Pattern>], store: Option<EntityId>, text: &str) -> Vec<Link> {
    let mut links: Vec<Link> = Vec::new();
    for pattern in patterns
        .iter()
        .filter(|pattern| store.is_none_or(|store| pattern.store == store))
    {
        for found in pattern.regex.find_iter(text) {
            if found.range().is_empty() {
                continue;
            }
            let duplicate = links.iter().any(|link| {
                link.range == found.range()
                    && link.plugin == pattern.plugin
                    && link.pattern == pattern.id
            });
            if !duplicate {
                links.push(Link {
                    range: found.range(),
                    plugin: pattern.plugin.clone(),
                    pattern: pattern.id.clone(),
                    text: found.as_str().to_string(),
                    tooltip: pattern.tooltip,
                    store: pattern.store,
                });
            }
        }
    }
    without_overlaps(links)
}

/// Sorted by start; of overlapping links the earlier one stays, of two at one place the longer.
fn without_overlaps(mut links: Vec<Link>) -> Vec<Link> {
    links.sort_by(|a, b| {
        a.range
            .start
            .cmp(&b.range.start)
            .then(b.range.end.cmp(&a.range.end))
    });
    let mut kept: Vec<Link> = Vec::with_capacity(links.len());
    for link in links {
        if kept
            .last()
            .is_none_or(|last| link.range.start >= last.range.end)
        {
            kept.push(link);
        }
    }
    kept
}

/// A live hub by its id.
pub(in crate::model::links) fn store_entity(store: EntityId) -> Option<Rc<LinkSink>> {
    REGISTRY.with_borrow(|registry| {
        registry
            .stores
            .get(&store)
            .filter(|sink| sink.hub.is_upgradable())
            .cloned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::links::{Target, targets};
    use std::ops::Range;

    fn link(range: Range<usize>, pattern: &str) -> Link {
        Link {
            range,
            plugin: Arc::from("test.plugin"),
            pattern: pattern.into(),
            text: String::new(),
            tooltip: false,
            store: EntityId::from(1u64),
        }
    }

    #[test]
    fn overlapping_links_keep_the_earlier_and_longer() {
        let kept = without_overlaps(vec![
            link(10..14, "b"),
            link(0..5, "a"),
            link(0..8, "long"),
            link(6..12, "late"),
        ]);
        let ranges: Vec<_> = kept.iter().map(|link| link.range.clone()).collect();
        assert_eq!(ranges, vec![0..8, 10..14]);
        assert_eq!(kept[0].pattern, "long");
    }

    #[test]
    fn patterns_match_by_window() {
        let window_a = EntityId::from(7u64);
        let window_b = EntityId::from(8u64);
        let pattern = |store, id: &str, regex: &str| {
            Rc::new(Pattern {
                store,
                plugin: Arc::from("flux.yandex"),
                id: id.into(),
                regex: Regex::new(regex).unwrap(),
                tooltip: true,
            })
        };
        let patterns = vec![
            pattern(window_a, "task", r"\b(?:TRACK|WEB)-\d+\b"),
            // The same plugin in another window: its links aren't found twice.
            pattern(window_b, "task", r"\b(?:TRACK|WEB)-\d+\b"),
        ];
        let text = "Fix TRACK-142 and WEB-7, not UTF-8";
        let found = find_in(&patterns, Some(window_a), text);
        let texts: Vec<_> = found.iter().map(|link| link.text.as_str()).collect();
        assert_eq!(texts, vec!["TRACK-142", "WEB-7"]);
        assert_eq!(&text[found[0].range.clone()], "TRACK-142");
        assert_eq!(
            find_in(&patterns, None, text).len(),
            2,
            "every window's, once"
        );
        assert!(find_in(&patterns, Some(EntityId::from(9u64)), text).is_empty());

        // A plugin's links leave out what is clickable already.
        let taken = [Range { start: 0, end: 8 }];
        let targets = targets(find_in(&patterns, None, text), &taken);
        assert_eq!(targets.len(), 1);
        assert!(matches!(&targets[0].1, Target::Plugin(link) if link.text == "WEB-7"));
        // Without windows that set patterns, there are none.
        assert!(find(None, text).is_empty());
    }
}

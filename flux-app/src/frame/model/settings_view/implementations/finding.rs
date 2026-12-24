//! The search of Settings: which pages answer, with what, in what order.

use std::collections::HashSet;

use crate::base::params::Query;
use crate::frame::model::settings_view::{Finding, Hit, Searched};

/// What answers the query, by pages: the page with the best answer first, equal ones in the sidebar's
/// order; so do the answers of a page. A page's own name goes before a parameter that answers as well.
pub(in crate::frame) fn find(query: &Query, pages: Vec<Searched>) -> Vec<Finding> {
    let mut found: Vec<(u8, Finding)> = Vec::new();
    for (index, page) in pages.into_iter().enumerate() {
        // Twice the score, and one more for the page itself.
        let mut hits: Vec<(u8, Hit)> = Vec::new();
        let own = query.score(&page.title, &page.lead, &[page.group.label()]);
        if own > 0 {
            hits.push((2 * own + 1, Hit::Page));
        }
        for param in page.params {
            let score = param.score(query, &page.path);
            if score > 0 {
                hits.push((2 * score, Hit::Param(Box::new(param))));
            }
        }
        for extra in page.extras {
            let score = extra.score(query, &page.path);
            if score > 0 {
                hits.push((2 * score, Hit::Extra(extra)));
            }
        }
        hits.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        if let Some((best, _)) = hits.first() {
            let best = *best;
            let hits = hits.into_iter().map(|(_, hit)| hit).collect();
            found.push((best, Finding { page: index, hits }));
        }
    }
    found.sort_by_key(|(best, _)| std::cmp::Reverse(*best));
    found.into_iter().map(|(_, finding)| finding).collect()
}

/// What is wrong with the pages as they are declared: a group in two places of the sidebar, two parameters
/// with one id (a link would lead to the first one, and they would share what is typed).
pub(in crate::frame) fn fault(pages: &[Searched]) -> Option<String> {
    let mut groups = Vec::new();
    let mut ids = HashSet::new();
    for page in pages {
        if groups.last() != Some(&page.group) {
            if groups.contains(&page.group) {
                return Some(format!("the group of “{}” is torn apart", page.title));
            }
            groups.push(page.group);
        }
        let repeated = page.params.iter().find(|param| !ids.insert(&param.id));
        if let Some(param) = repeated {
            return Some(format!("two parameters are “{}”", param.id));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::params::{Extra, Param};
    use crate::frame::model::settings_view::Group;

    fn page(
        group: Group,
        title: &'static str,
        params: &[&'static str],
        extras: &[&'static str],
    ) -> Searched {
        let param = |label: &&'static str| {
            Param::switch(*label, *label, true, true, |_, _, _| {}).hint("Works at once.")
        };
        let extra = |label: &&'static str| Extra {
            id: (*label).into(),
            label: (*label).into(),
            hint: Default::default(),
            words: "engine".into(),
        };
        Searched {
            group,
            title: title.into(),
            lead: Default::default(),
            path: format!("{} › {title}", group.label()).into(),
            params: params.iter().map(param).collect(),
            extras: extras.iter().map(extra).collect(),
        }
    }

    fn told(query: &str) -> Vec<(usize, Vec<String>)> {
        let pages = vec![
            page(
                Group::Basics,
                "Editor look",
                &["Font size", "Ask in the editor"],
                &[],
            ),
            page(
                Group::Coding,
                "Editor",
                &["Wrap lines", "Editor font"],
                &["Servers"],
            ),
            page(Group::Flux, "Updates", &["Check by itself"], &["Version"]),
        ];
        find(&Query::new(query), pages)
            .into_iter()
            .map(|finding| {
                let hits = finding.hits.iter().map(|hit| match hit {
                    Hit::Page => "page".to_string(),
                    Hit::Param(param) => param.label.to_string(),
                    Hit::Extra(extra) => format!("extra {}", extra.label),
                });
                (finding.page, hits.collect())
            })
            .collect()
    }

    fn found(page: usize, hits: &[&str]) -> (usize, Vec<String>) {
        (page, hits.iter().map(|hit| hit.to_string()).collect())
    }

    #[test]
    fn the_best_answers_come_first_and_equal_ones_as_in_the_sidebar() {
        // The names, then what is only on a page with such a name.
        assert_eq!(
            told("editor"),
            [
                found(0, &["page", "Ask in the editor", "Font size"]),
                found(1, &["page", "Editor font", "Wrap lines", "extra Servers"]),
            ]
        );
        // The page whose parameter begins with the word goes before the first one of the sidebar.
        assert_eq!(told("wrap"), [found(1, &["Wrap lines"])]);
        assert_eq!(
            told("font"),
            [found(0, &["Font size"]), found(1, &["Editor font"])]
        );
        assert_eq!(told("engine version"), [found(2, &["extra Version"])]);
        assert!(told("nothing like that").is_empty());
        assert!(told("  ").is_empty());
    }
    #[test]
    fn a_torn_group_and_a_repeated_id_are_told() {
        let good = || {
            vec![
                page(Group::Basics, "One", &["a", "b"], &[]),
                page(Group::Basics, "Two", &["c"], &["a"]),
                page(Group::Flux, "Three", &["d"], &[]),
            ]
        };
        assert_eq!(fault(&good()), None);
        let mut torn = good();
        torn.push(page(Group::Basics, "Four", &[], &[]));
        assert!(fault(&torn).is_some_and(|told| told.contains("Four")));
        let mut repeated = good();
        repeated.push(page(Group::Flux, "Four", &["b"], &[]));
        assert!(fault(&repeated).is_some_and(|told| told.contains("“b”")));
    }
}

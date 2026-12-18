//! Filtering and ranking the items by the query.

use std::collections::BTreeMap;

use flux_core::text::line_start;
use flux_core::{Assoc, Rope};
use flux_search::match_list;

use crate::editor::ui::completion::{Item, ItemList, MAX_QUERY_CHARS, Match};

// --- Filtering ---

/// Items grouped by where their query starts (their edit's start, or the word's): the query text
/// of each group and its items. Almost always a single group.
pub(in crate::editor::ui::completion) fn query_groups(
    list: &ItemList,
    text: &Rope,
    cursor: usize,
    word_start: usize,
) -> Vec<(String, Vec<usize>)> {
    let line = line_start(text, text.char_to_line(cursor));
    let mut starts: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut mapped: BTreeMap<usize, usize> = BTreeMap::new();
    for (i, item) in list.items.iter().enumerate() {
        let start = item
            .edit_start
            .map(|start| {
                *mapped
                    .entry(start)
                    .or_insert_with(|| list.origin.map(start, Assoc::Before))
            })
            .filter(|&start| start >= line && start <= cursor && cursor - start <= MAX_QUERY_CHARS)
            .unwrap_or(word_start.min(cursor));
        starts.entry(start).or_default().push(i);
    }
    starts
        .into_iter()
        .map(|(start, items)| (text.slice(start..cursor).to_string(), items))
        .collect()
}

/// Fuzzy matches of the items against their group's query, best first: prefix matches, then by
/// score, then the main server's before the helpers', then in the server's order.
pub(in crate::editor::ui::completion) fn rank(
    items: &[Item],
    groups: &[(String, Vec<usize>)],
) -> Vec<Match> {
    let mut matches = Vec::new();
    for (query, members) in groups {
        let pattern = escape_query(query);
        let filters: Vec<&str> = members.iter().map(|&i| items[i].filter_text()).collect();
        let found = match_list(&pattern, &filters);
        // Positions are in the filter text; when the label doesn't start with it, they are
        // computed on the label.
        let mut on_label = Vec::new();
        for fuzzy in found {
            let index = members[fuzzy.index];
            let filter = filters[fuzzy.index];
            let label = items[index].lsp.label.as_str();
            let positions = if label.starts_with(filter) {
                fuzzy.positions
            } else {
                on_label.push(matches.len());
                Vec::new()
            };
            matches.push(Match {
                item: index,
                score: fuzzy.score,
                prefix: starts_with_ignoring_case(filter, query),
                positions,
            });
        }
        if !on_label.is_empty() && !query.is_empty() {
            let labels: Vec<&str> = on_label
                .iter()
                .map(|&m| items[matches[m].item].lsp.label.as_str())
                .collect();
            for fuzzy in match_list(&pattern, &labels) {
                matches[on_label[fuzzy.index]].positions = fuzzy.positions;
            }
        }
    }
    matches.sort_by(|a, b| {
        b.prefix
            .cmp(&a.prefix)
            .then(b.score.cmp(&a.score))
            // The main server's before the helpers': their `sortText`s don't compare.
            .then(items[a.item].source.cmp(&items[b.item].source))
            .then_with(|| items[a.item].sort_text().cmp(items[b.item].sort_text()))
            .then_with(|| items[a.item].lsp.label.cmp(&items[b.item].lsp.label))
    });
    matches
}

/// The query is a word, but nucleo gives `!`, `^`, `'` at the start and `$` at the end a meaning:
/// those are escaped.
fn escape_query(query: &str) -> String {
    let mut pattern = String::with_capacity(query.len() + 2);
    if query.starts_with(['!', '^', '\'']) {
        pattern.push('\\');
    }
    pattern.push_str(query);
    if pattern.ends_with('$') {
        pattern.insert(pattern.len() - 1, '\\');
    }
    pattern
}

pub(in crate::editor::ui::completion) fn starts_with_ignoring_case(
    text: &str,
    prefix: &str,
) -> bool {
    let mut text = text.chars().flat_map(char::to_lowercase);
    prefix
        .chars()
        .flat_map(char::to_lowercase)
        .all(|c| text.next() == Some(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::lsp_types::CompletionItem;

    fn item(label: &str) -> Item {
        Item {
            lsp: CompletionItem {
                label: label.to_string(),
                ..Default::default()
            },
            source: 0,
            resolved: true,
            edit_start: None,
            docs: None,
        }
    }

    fn labels(items: &[Item], matches: &[Match]) -> Vec<String> {
        matches
            .iter()
            .map(|m| items[m.item].lsp.label.clone())
            .collect()
    }

    fn ranked(items: &[Item], query: &str) -> Vec<String> {
        let all = (0..items.len()).collect();
        labels(items, &rank(items, &[(query.to_string(), all)]))
    }

    #[test]
    fn prefix_matches_come_first_then_server_order() {
        let mut items: Vec<Item> = ["file_len", "length", "len", "LineEnding", "zzz"]
            .into_iter()
            .map(item)
            .collect();
        // The server ranks `length` above `len`.
        items[1].lsp.sort_text = Some("0".into());
        items[2].lsp.sort_text = Some("1".into());
        let le = ranked(&items, "le");
        assert_eq!(le[..2], ["length", "len"]);
        // The rest by score; "zzz" doesn't match.
        assert_eq!(le.len(), 4);
        assert!(le.contains(&"LineEnding".to_string()) && le.contains(&"file_len".to_string()));
        // Without a query: all of them, in the server's order (sortText, then label).
        assert_eq!(
            ranked(&items, ""),
            ["length", "len", "LineEnding", "file_len", "zzz"]
        );
    }

    #[test]
    fn filter_text_filters_and_label_positions_highlight() {
        let mut items = vec![item("push(…)"), item("pop()")];
        items[0].lsp.filter_text = Some("push".into());
        let all = vec![0, 1];
        let matches = rank(&items, &[("pu".to_string(), all)]);
        assert_eq!(labels(&items, &matches), ["push(…)"]);
        assert_eq!(matches[0].positions, [0, 1]);
        // The filter text is not the label's start: positions come from the label.
        let mut items = vec![item("self.value")];
        items[0].lsp.filter_text = Some("value".into());
        let matches = rank(&items, &[("val".to_string(), vec![0])]);
        assert_eq!(matches[0].positions, [5, 6, 7]);
    }

    #[test]
    fn queries_with_nucleo_syntax_are_literal() {
        let items = vec![item("$el"), item("el$"), item("element")];
        assert_eq!(escape_query("el$"), "el\\$");
        assert_eq!(escape_query("^a"), "\\^a");
        assert!(ranked(&items, "el$").contains(&"el$".to_string()));
        assert_eq!(ranked(&items, "$e"), ["$el"]);
    }
}

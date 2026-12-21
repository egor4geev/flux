use nucleo::pattern::{CaseMatching, Normalization, Pattern};
use nucleo::{Config, Matcher, Utf32Str};

use crate::model::fuzzy::{FuzzyMatch, Haystack, char_positions};

/// Matches the query against a list of strings. The result is sorted by descending score, with ties
/// kept in the original order. An empty query gives all items in order, without positions.
pub fn match_list<S: AsRef<str>>(query: &str, items: &[S]) -> Vec<FuzzyMatch> {
    let pattern = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart);
    if pattern.atoms.is_empty() {
        return (0..items.len())
            .map(|index| FuzzyMatch {
                index,
                score: 0,
                positions: Vec::new(),
            })
            .collect();
    }
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = Vec::new();
    let mut indices = Vec::new();
    let mut matches: Vec<FuzzyMatch> = items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let item = item.as_ref();
            indices.clear();
            let score =
                pattern.indices(Utf32Str::new(item, &mut buf), &mut matcher, &mut indices)?;
            Some(FuzzyMatch {
                index,
                score,
                positions: char_positions(item, &mut indices, Haystack::Str),
            })
        })
        .collect();
    matches.sort_by(|a, b| b.score.cmp(&a.score).then(a.index.cmp(&b.index)));
    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(query: &str, items: &[&str]) -> Vec<String> {
        match_list(query, items)
            .into_iter()
            .map(|m| items[m.index].to_string())
            .collect()
    }

    #[test]
    fn empty_query_keeps_everything_in_order() {
        let items = ["b", "a", "c"];
        let matches = match_list("  ", &items);
        assert_eq!(
            matches.iter().map(|m| m.index).collect::<Vec<_>>(),
            [0, 1, 2]
        );
        assert!(matches.iter().all(|m| m.positions.is_empty()));
    }

    #[test]
    fn filters_and_ranks_by_score() {
        let items = [
            "editor: move word left",
            "workspace: close tab",
            "editor: move left",
        ];
        assert_eq!(
            labels("mvleft", &items),
            ["editor: move left", "editor: move word left"]
        );
        assert_eq!(labels("close", &items), ["workspace: close tab"]);
        assert!(labels("zzz", &items).is_empty());
    }

    #[test]
    fn words_match_independently_and_smart_case() {
        let items = ["Save File", "save all", "open file"];
        assert_eq!(labels("file save", &items), ["Save File"]);
        assert_eq!(labels("Save", &items), ["Save File"]);
        assert_eq!(labels("save", &items).len(), 2);
    }

    #[test]
    fn positions_are_char_indices() {
        let m = &match_list("ml", &["move left"])[0];
        assert_eq!(m.positions, [0, 5]);
        // Cyrillic: nucleo counts graphemes, we count characters.
        let m = &match_list("пф", &["путь к файлу"])[0];
        assert_eq!(m.positions, [0, 7]);
        // A multi-character emoji before the match.
        let m = &match_list("ok", &["👍🏽 ok"])[0];
        assert_eq!(m.positions, [3, 4]);
        // A combining accent: the first characters of the graphemes are ASCII, so nucleo counts
        // bytes.
        let m = &match_list("ex", &["e\u{301}x"])[0];
        assert_eq!(m.positions, [0, 2]);
    }
}

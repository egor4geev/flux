use std::collections::HashSet;

use flux_search::FuzzyMatch;

use crate::i18n::tr;
use crate::search::ui::command_palette::Row;

/// With an empty query: the `recent` commands (in that order) under Recently Used, then the rest
/// in the list's order under Other Commands; nothing used — the list as it is, without headings.
pub(in crate::search::ui::command_palette) fn grouped_rows(
    all: Vec<FuzzyMatch>,
    recent: &[usize],
) -> Vec<Row> {
    if recent.is_empty() {
        return all.into_iter().map(Row::Command).collect();
    }
    let on_top: HashSet<usize> = recent.iter().copied().collect();
    let mut rows = Vec::with_capacity(all.len() + 2);
    rows.push(Row::Heading(tr("Recently Used")));
    rows.extend(recent.iter().map(|&index| {
        Row::Command(FuzzyMatch {
            index,
            score: 0,
            positions: Vec::new(),
        })
    }));
    let rest: Vec<Row> = all
        .into_iter()
        .filter(|found| !on_top.contains(&found.index))
        .map(Row::Command)
        .collect();
    if !rest.is_empty() {
        rows.push(Row::Heading(tr("Other Commands")));
        rows.extend(rest);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows as text: "# Heading", or the command's index.
    fn rows_text(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| match row {
                Row::Heading(heading) => format!("# {heading}"),
                Row::Command(found) => found.index.to_string(),
            })
            .collect()
    }

    fn all(count: usize) -> Vec<FuzzyMatch> {
        flux_search::match_list("", &vec!["x"; count])
    }

    #[test]
    fn recently_used_come_first_and_only_once() {
        // Nothing used: the list as it is, without headings.
        assert_eq!(rows_text(&grouped_rows(all(3), &[])), ["0", "1", "2"]);
        // The used ones on top in their order, the rest below without them.
        assert_eq!(
            rows_text(&grouped_rows(all(5), &[3, 0])),
            [
                "# Recently Used",
                "3",
                "0",
                "# Other Commands",
                "1",
                "2",
                "4"
            ]
        );
        // Everything used: no empty group below.
        assert_eq!(
            rows_text(&grouped_rows(all(2), &[1, 0])),
            ["# Recently Used", "1", "0"]
        );
    }
}

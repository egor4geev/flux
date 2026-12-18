use std::collections::HashMap;

use flux_plugin::api::picker::PickerItem;
use flux_plugin::api::ui::Span;
use flux_search::match_list;
use gpui::{FontWeight, StyledText, TextRun, font};

use crate::base::theme::{self, UiColors};
use crate::plugins::ui::picker::Row;
use crate::plugins::view::{single_line, tone_color};

/// The text the query matches: the label's spans on one line.
pub(in crate::plugins::ui::picker) fn label_of(item: &PickerItem) -> String {
    item.label
        .iter()
        .map(|span| single_line(&span.text))
        .collect()
}

/// The rows for `query`: all items without one; the matching ones with one — by how well they
/// match, or, when the items have groups, in their groups' order (a heading over each group with
/// matches; the groups in the order of their first item).
pub(in crate::plugins::ui::picker) fn rows(items: &[PickerItem], query: &str) -> Vec<Row> {
    let labels: Vec<String> = items.iter().map(label_of).collect();
    let matches = match_list(query, &labels);
    if items.iter().all(|item| item.group.is_none()) {
        return matches
            .into_iter()
            .map(|found| Row::Item {
                index: found.index,
                positions: found.positions,
            })
            .collect();
    }
    let mut positions: HashMap<usize, Vec<usize>> = matches
        .into_iter()
        .map(|found| (found.index, found.positions))
        .collect();
    let mut groups: Vec<Option<&str>> = Vec::new();
    for item in items {
        let group = item.group.as_deref();
        if !groups.contains(&group) {
            groups.push(group);
        }
    }
    let mut rows = Vec::new();
    for group in groups {
        let members: Vec<usize> = (0..items.len())
            .filter(|&index| {
                items[index].group.as_deref() == group && positions.contains_key(&index)
            })
            .collect();
        if members.is_empty() {
            continue;
        }
        if let Some(group) = group {
            rows.push(Row::Heading(single_line(group).into()));
        }
        for index in members {
            let positions = positions.remove(&index).unwrap_or_default();
            rows.push(Row::Item { index, positions });
        }
    }
    rows
}

/// An item's label: its spans' tones, weights and fonts, and the characters the query matched in
/// the match color.
pub(in crate::plugins::ui::picker) fn label_text(
    spans: &[Span],
    positions: &[usize],
    ui: UiColors,
) -> StyledText {
    let mut text = String::new();
    let mut runs: Vec<TextRun> = Vec::new();
    let mut positions = positions.iter().copied().peekable();
    let mut index = 0;
    for span in spans.iter().filter(|span| !span.text.is_empty()) {
        let piece = single_line(&span.text);
        let mut run_font = font(if span.code {
            theme::code_font()
        } else {
            theme::UI_FONT
        });
        if span.bold {
            run_font.weight = FontWeight::SEMIBOLD;
        }
        let background = span.highlight.then_some(ui.search_match);
        for c in piece.chars() {
            let color = if positions.next_if_eq(&index).is_some() {
                ui.match_text
            } else {
                tone_color(span.tone, ui)
            };
            match runs.last_mut() {
                Some(run)
                    if run.color == color
                        && run.font == run_font
                        && run.background_color == background =>
                {
                    run.len += c.len_utf8()
                }
                _ => runs.push(TextRun {
                    len: c.len_utf8(),
                    font: run_font.clone(),
                    color,
                    background_color: background,
                    underline: None,
                    strikethrough: None,
                }),
            }
            index += 1;
        }
        text.push_str(&piece);
    }
    StyledText::new(text).with_runs(runs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_plugin::api::ui::Tone;

    fn item(key: &str, label: &str, group: Option<&str>) -> PickerItem {
        PickerItem {
            key: key.into(),
            icon: None,
            label: vec![Span {
                text: label.into(),
                tone: Tone::Normal,
                bold: false,
                code: false,
                highlight: false,
            }],
            detail: None,
            badge: None,
            group: group.map(str::to_string),
            avatar: None,
        }
    }

    fn shape(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| match row {
                Row::Heading(heading) => format!("# {heading}"),
                Row::Item { index, .. } => index.to_string(),
            })
            .collect()
    }

    #[test]
    fn groups_keep_the_order_of_their_first_item() {
        let items = [
            item("a", "Daily", Some("Today")),
            item("b", "Review", Some("Tomorrow")),
            item("c", "Retro", Some("Today")),
            item("d", "Lunch", None),
        ];
        assert_eq!(
            shape(&rows(&items, "")),
            ["# Today", "0", "2", "# Tomorrow", "1", "3"]
        );
        // A query keeps the groups with matches, in the same order.
        assert_eq!(
            shape(&rows(&items, "re")),
            ["# Today", "2", "# Tomorrow", "1"]
        );
    }

    #[test]
    fn without_groups_the_best_match_comes_first() {
        let items = [
            item("1", "TRACK-142 Fix the sign-in", None),
            item("2", "TRACK-7 Sign the build", None),
            item("3", "WEB-9 Footer", None),
        ];
        let found = rows(&items, "sign");
        assert_eq!(found.len(), 2);
        assert!(shape(&found).iter().all(|row| row != "2"));
        // The matched characters are known for the highlight.
        assert!(found.iter().all(|row| matches!(
            row,
            Row::Item { positions, .. } if positions.len() == 4
        )));
        assert_eq!(rows(&items, "").len(), 3);
    }

    #[test]
    fn a_label_is_its_spans_on_one_line() {
        let mut two = item("k", "TRACK-1", None);
        two.label.push(Span {
            text: " Fix\nit".into(),
            tone: Tone::Muted,
            bold: true,
            code: false,
            highlight: false,
        });
        assert_eq!(label_of(&two), "TRACK-1 Fix it");
    }
}

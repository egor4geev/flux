use crate::plugins::emoji::{self, Emoji};
use crate::plugins::model::conversation::panel::{EmojiSection, Row, slot};
use flux_plugin::api::ui::{History, PanelContent, PanelItem, PanelTab};

/// `panel-load-more` goes out with this many rows or fewer below the screen.
const MORE_WITHIN: usize = 4;

/// Replace matching items in all sections when a panel update arrives.
pub(in crate::plugins) fn replace_items(content: &mut PanelContent, items: Vec<PanelItem>) {
    for item in items {
        for section in &mut content.sections {
            for old in &mut section.items {
                if old.key == item.key {
                    *old = item.clone();
                }
            }
        }
    }
}

/// The emoji tab's sections: the recent ones and the categories, or what the search found.
/// Built when the panel refreshes its rows.
pub(in crate::plugins) fn emoji_sections(
    queries: &[String; 3],
    recent: &[&'static Emoji],
) -> Vec<EmojiSection> {
    let query = queries[slot(PanelTab::Emoji)].trim();
    if !query.is_empty() {
        return vec![EmojiSection {
            title: "",
            icon: None,
            items: emoji::search(query),
        }];
    }
    let recent = (!recent.is_empty()).then(|| EmojiSection {
        title: "Recent",
        icon: None,
        items: recent.to_vec(),
    });
    recent
        .into_iter()
        .chain(emoji::categories().iter().map(|category| EmojiSection {
            title: category.title,
            icon: Some(category.icon),
            items: category.emoji().iter().collect(),
        }))
        .collect()
}

/// The section a row belongs to.
/// Used after the list is laid out.
pub(in crate::plugins) fn section_of(rows: &[Row], row: usize) -> usize {
    rows[..=row.min(rows.len().saturating_sub(1))]
        .iter()
        .rev()
        .find_map(|row| match row {
            Row::Heading(section) | Row::Items { section, .. } => Some(*section),
            _ => None,
        })
        .unwrap_or(0)
}

/// The row of a section's heading (or its first row).
/// Used when a section is chosen in the strip.
pub(in crate::plugins) fn row_of(rows: &[Row], section: usize) -> Option<usize> {
    rows.iter().position(|row| match row {
        Row::Heading(at) | Row::Items { section: at, .. } => *at == section,
        _ => false,
    })
}

/// The keys of the first and the last item on screen.
/// After layout, also decide whether to request another page.
pub(in crate::plugins) fn visible_items(
    content: &PanelContent,
    all_rows: &[Row],
    first: usize,
    last: usize,
    asked_more: bool,
) -> (Option<(String, String)>, bool) {
    let key = |row: &Row, first: bool| match row {
        Row::Items {
            section,
            start,
            end,
            ..
        } => {
            let items = &content.sections[*section].items;
            items
                .get(if first { *start } else { end - 1 })
                .map(|item| item.key.clone())
        }
        _ => None,
    };
    let rows = &all_rows[first..=last.min(all_rows.len() - 1)];
    let range = rows
        .iter()
        .find_map(|row| key(row, true))
        .zip(rows.iter().rev().find_map(|row| key(row, false)));
    let more =
        content.more == History::More && last + MORE_WITHIN + 1 >= all_rows.len() && !asked_more;
    (range, more)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::model::conversation::panel::{gif_layout, gif_width, plugin_rows};
    use flux_plugin::api::ui::{ImageShape, ImageSpec, PanelSection};

    #[test]
    fn search_replaces_recent_and_categories() {
        let recent = [&emoji::categories()[0].emoji()[0]];
        let mut queries = [" ".to_string(), "stickers".into(), "gifs".into()];
        let sections = emoji_sections(&queries, &recent);
        assert_eq!(sections.len(), emoji::categories().len() + 1);
        assert_eq!(sections[0].title, "Recent");
        assert_eq!(sections[0].items[0].text, recent[0].text);
        queries[0] = " cat ".into();
        let found = emoji_sections(&queries, &recent);
        assert_eq!(found.len(), 1);
        assert!(found[0].title.is_empty());
        assert!(found[0].items.iter().any(|emoji| emoji.text == "🐱"));
    }

    fn item(key: &str) -> PanelItem {
        PanelItem {
            key: key.into(),
            image: ImageSpec {
                path: None,
                full: None,
                preview: None,
                width: 0,
                height: 0,
                shape: ImageShape::Square,
                play: false,
                label: None,
                progress: None,
                animation: None,
            },
            video: None,
            emoji: None,
        }
    }

    #[test]
    fn visible_keys_skip_headings_and_loading_rows() {
        let mut content = PanelContent {
            tab: PanelTab::Stickers,
            query: String::new(),
            more: History::Loading,
            sections: ["a", "b"]
                .into_iter()
                .map(|key| PanelSection {
                    key: key.into(),
                    title: key.into(),
                    icon: None,
                    items: vec![item("shared"), item(key)],
                })
                .collect(),
        };
        let mut replacement = item("shared");
        replacement.emoji = Some("🐱".into());
        replace_items(&mut content, vec![replacement]);
        for section in &content.sections {
            assert_eq!(section.items[0].emoji.as_deref(), Some("🐱"));
            assert!(section.items[1].emoji.is_none());
        }
        let rows = plugin_rows(&content, content.tab);
        assert_eq!(rows.last(), Some(&Row::Loading));
        assert_eq!(row_of(&rows, 1), Some(2));
        assert_eq!(section_of(&rows, 4), 1);
        assert_eq!(
            visible_items(&content, &rows, 0, 4, false),
            (Some(("shared".into(), "b".into())), false)
        );
        content.more = History::More;
        let rows = plugin_rows(&content, content.tab);
        assert!(visible_items(&content, &rows, 2, 3, false).1);
        assert!(!visible_items(&content, &rows, 2, 3, true).1);
    }

    #[test]
    fn only_full_gif_rows_stretch() {
        let items = [item("a"), item("b"), item("c"), item("d")];
        let (total, room, full) = gif_layout(&items, 82.);
        assert!(full);
        assert_eq!(gif_width(&items[0], 82., total, room, full) * 4., room);
        let (total, room, full) = gif_layout(&items[..1], 96.);
        assert!(!full);
        assert_eq!(gif_width(&items[0], 96., total, room, full), 96.);
    }
}

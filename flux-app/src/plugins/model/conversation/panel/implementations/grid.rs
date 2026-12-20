use flux_plugin::api::ui::{History, PanelContent, PanelItem, PanelTab};

use crate::plugins::model::conversation::panel::{EmojiSection, Row};

/// The panel's size.
pub(in crate::plugins) const WIDTH: f32 = 360.;

/// The grid's inset from the panel's sides.
pub(in crate::plugins) const INSET: f32 = 8.;

/// The grid's width: the panel's less its border and the insets.
const GRID: f32 = WIDTH - 2. - 2. * INSET;

/// Emoji: a square cell each, this many to a row.
const EMOJI_COLUMNS: usize = 9;

pub(in crate::plugins) const EMOJI_CELL: f32 = GRID / EMOJI_COLUMNS as f32;

/// Stickers: fit into a square of [`STICKER_SIZE`] in a cell, this many to a row.
const STICKER_COLUMNS: usize = 4;

pub(in crate::plugins) const STICKER_ROW: f32 = 80.;

pub(in crate::plugins) const STICKER_SIZE: f32 = 72.;

pub(in crate::plugins) const STICKER_CELL: f32 = GRID / STICKER_COLUMNS as f32;

/// GIFs: rows about this tall, filled edge to edge.
const GIF_HEIGHT: f32 = 96.;

pub(in crate::plugins) const GIF_GAP: f32 = 4.;

/// A GIF's proportions are kept within these.
const GIF_ASPECT: (f32, f32) = (0.5, 2.5);

/// The emoji tab's rows: each section's heading and its emoji, [`EMOJI_COLUMNS`] to a row.
pub(in crate::plugins) fn emoji_rows(sections: &[EmojiSection]) -> Vec<Row> {
    let mut rows = Vec::new();
    for (index, section) in sections.iter().enumerate() {
        if !section.title.is_empty() {
            rows.push(Row::Heading(index));
        }
        for start in (0..section.items.len()).step_by(EMOJI_COLUMNS) {
            rows.push(Row::Items {
                section: index,
                start,
                end: (start + EMOJI_COLUMNS).min(section.items.len()),
                height: EMOJI_CELL,
            });
        }
    }
    if rows.is_empty() {
        rows.push(Row::Empty);
    }
    rows
}

/// A plugin tab's rows: each section's heading (if it has a title) and its items — stickers
/// [`STICKER_COLUMNS`] to a row, GIFs in rows of their proportions; a spinner while more loads.
pub(in crate::plugins) fn plugin_rows(content: &PanelContent, tab: PanelTab) -> Vec<Row> {
    let mut rows = Vec::new();
    for (index, section) in content.sections.iter().enumerate() {
        if section.items.is_empty() {
            continue;
        }
        if !section.title.is_empty() {
            rows.push(Row::Heading(index));
        }
        match tab {
            PanelTab::Gifs => {
                let aspects: Vec<f32> = section.items.iter().map(gif_aspect).collect();
                for (start, end, height) in justify(&aspects, GRID, GIF_HEIGHT, GIF_GAP) {
                    rows.push(Row::Items {
                        section: index,
                        start,
                        end,
                        height,
                    });
                }
            }
            _ => {
                for start in (0..section.items.len()).step_by(STICKER_COLUMNS) {
                    rows.push(Row::Items {
                        section: index,
                        start,
                        end: (start + STICKER_COLUMNS).min(section.items.len()),
                        height: STICKER_ROW,
                    });
                }
            }
        }
    }
    if rows.is_empty() && content.more != History::Loading {
        rows.push(Row::Empty);
    }
    if content.more == History::Loading {
        rows.push(Row::Loading);
    }
    rows
}

/// A GIF's width to its height, from its poster's size (unknown — a square), within
/// [`GIF_ASPECT`].
fn gif_aspect(item: &PanelItem) -> f32 {
    let (width, height) = (item.image.width, item.image.height);
    if width == 0 || height == 0 {
        return 1.;
    }
    (width as f32 / height as f32).clamp(GIF_ASPECT.0, GIF_ASPECT.1)
}

/// Pictures of these proportions in rows `width` wide: each row takes pictures until they are as
/// wide as the row at `height`, then is scaled to fill it exactly (so a little lower); the last
/// row, not full, keeps `height`. Rows as (start, end, height), whole pixels tall.
fn justify(aspects: &[f32], width: f32, height: f32, gap: f32) -> Vec<(usize, usize, f32)> {
    let mut rows = Vec::new();
    let (mut start, mut sum) = (0, 0.);
    for (index, aspect) in aspects.iter().enumerate() {
        sum += aspect;
        let gaps = gap * (index - start) as f32;
        if sum * height + gaps >= width {
            rows.push((start, index + 1, ((width - gaps) / sum).floor().max(1.)));
            start = index + 1;
            sum = 0.;
        }
    }
    if start < aspects.len() {
        rows.push((start, aspects.len(), height));
    }
    rows
}

/// A full row of GIFs: their widths fill it; the last row keeps their own.
/// Compute the proportions and available width before drawing the row.
pub(in crate::plugins) fn gif_layout(items: &[PanelItem], height: f32) -> (f32, f32, bool) {
    let total: f32 = items.iter().map(gif_aspect).sum();
    let room = GRID - GIF_GAP * items.len().saturating_sub(1) as f32;
    let full = (total * height - room).abs() < height;
    (total, room, full)
}

/// The width of one GIF as its cell is drawn.
pub(in crate::plugins) fn gif_width(
    item: &PanelItem,
    height: f32,
    total: f32,
    room: f32,
    full: bool,
) -> f32 {
    if full {
        room * gif_aspect(item) / total
    } else {
        (gif_aspect(item) * height).floor()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::emoji;

    #[test]
    fn gifs_fill_their_rows() {
        // Four squares at 100 px in a row 310 wide (gaps 10): three fill it, scaled to 100.
        let rows = justify(&[1., 1., 1., 1.], 310., 100., 5.);
        assert_eq!(rows, [(0, 3, 100.), (3, 4, 100.)]);
        // A wide one and a tall one: the row is scaled down to fit.
        let rows = justify(&[2., 0.5, 1.], 300., 100., 0.);
        assert_eq!(rows, [(0, 3, 85.)]);
        assert!(justify(&[], 300., 100., 4.).is_empty());
    }

    #[test]
    fn emoji_rows_go_by_section() {
        let sections = vec![
            EmojiSection {
                title: "Recent",
                icon: None,
                items: emoji::categories()[0].emoji()[..3].iter().collect(),
            },
            EmojiSection {
                title: "Flags",
                icon: Some("🏁"),
                items: emoji::categories()[7].emoji()[..10].iter().collect(),
            },
        ];
        let rows = emoji_rows(&sections);
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0], Row::Heading(0));
        assert!(matches!(
            rows[1],
            Row::Items {
                section: 0,
                start: 0,
                end: 3,
                ..
            }
        ));
        assert_eq!(rows[2], Row::Heading(1));
        assert!(matches!(
            rows[4],
            Row::Items {
                section: 1,
                start: 9,
                end: 10,
                ..
            }
        ));
        // The search's results have no heading; nothing found — an empty row.
        let found = vec![EmojiSection {
            title: "",
            icon: None,
            items: Vec::new(),
        }];
        assert_eq!(emoji_rows(&found), [Row::Empty]);
    }
}

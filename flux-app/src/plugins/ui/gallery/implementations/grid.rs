use flux_plugin::api::ui::GalleryItem;

use crate::plugins::ui::gallery::{Grid, Row};

/// Between squares and rows.
pub(in crate::plugins::ui::gallery) const GAP: f32 = 3.;

/// The grid's inset from the window's edges.
pub(in crate::plugins::ui::gallery) const INSET: f32 = 8.;

/// A group's heading row.
const HEADING_HEIGHT: f32 = 32.;

/// A square is at least this wide while there are three a row or more…
const MIN_SIDE: f32 = 110.;

/// …and a row holds three to five.
const MIN_COLUMNS: usize = 3;

const MAX_COLUMNS: usize = 5;

impl Grid {
    pub(in crate::plugins::ui::gallery) fn new(items: &[GalleryItem], width: f32) -> Self {
        let width = (width - 2. * INSET).max(MIN_SIDE);
        let columns =
            (((width + GAP) / (MIN_SIDE + GAP)).floor() as usize).clamp(MIN_COLUMNS, MAX_COLUMNS);
        let side = ((width - GAP * (columns - 1) as f32) / columns as f32).floor();
        let mut rows = Vec::new();
        let mut y = 0.;
        let mut group: Option<&str> = None;
        let mut start = 0;
        while start < items.len() {
            let heading = items[start].group.as_deref();
            if heading.is_some() && heading != group {
                rows.push((
                    Row::Heading(heading.unwrap_or_default().to_string().into()),
                    y,
                ));
                y += HEADING_HEIGHT;
            }
            group = heading;
            // A row ends at its width or where the next group starts.
            let mut end = start + 1;
            while end < items.len()
                && end - start < columns
                && items[end].group.as_deref() == heading
            {
                end += 1;
            }
            rows.push((Row::Squares(start..end), y));
            y += side + GAP;
            start = end;
        }
        Self {
            rows,
            side,
            height: y,
        }
    }

    pub(in crate::plugins::ui::gallery) fn row_height(&self, row: &Row) -> f32 {
        match row {
            Row::Heading(_) => HEADING_HEIGHT,
            Row::Squares(_) => self.side + GAP,
        }
    }

    /// The rows touching `top..bottom`, by index.
    pub(in crate::plugins::ui::gallery) fn rows_in(
        &self,
        top: f32,
        bottom: f32,
    ) -> impl Iterator<Item = usize> + '_ {
        self.rows
            .iter()
            .enumerate()
            .filter(move |(_, (row, y))| *y + self.row_height(row) > top && *y < bottom)
            .map(|(ix, _)| ix)
    }

    /// The first and the last item of the squares touching `top..bottom`.
    pub(in crate::plugins::ui::gallery) fn items_in(
        &self,
        top: f32,
        bottom: f32,
    ) -> Option<(usize, usize)> {
        let mut seen = self
            .rows_in(top, bottom)
            .filter_map(|ix| match &self.rows[ix].0 {
                Row::Squares(items) if !items.is_empty() => Some(items.clone()),
                _ => None,
            });
        let first = seen.next()?;
        let last = seen.last().unwrap_or_else(|| first.clone());
        Some((first.start, last.end - 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_plugin::api::ui::{ImageShape, ImageSpec};

    fn item(key: &str, group: Option<&str>) -> GalleryItem {
        GalleryItem {
            key: key.to_string(),
            image: ImageSpec {
                path: None,
                full: None,
                preview: None,
                width: 0,
                height: 0,
                progress: None,
                shape: ImageShape::Square,
                label: None,
                play: false,
                animation: None,
            },
            group: group.map(str::to_string),
            video: None,
        }
    }

    #[test]
    fn rows_fill_up_to_the_width_and_break_at_groups() {
        let items: Vec<GalleryItem> = (0..5)
            .map(|ix| item(&ix.to_string(), Some("November")))
            .chain((5..7).map(|ix| item(&ix.to_string(), Some("October"))))
            .collect();
        // Three a row at 400 (384 inside the insets): 126 + 3 + 126 + 3 + 126.
        let grid = Grid::new(&items, 400.);
        let shape: Vec<Row> = grid.rows.iter().map(|(row, _)| row.clone()).collect();
        assert_eq!(
            shape,
            vec![
                Row::Heading("November".into()),
                Row::Squares(0..3),
                Row::Squares(3..5),
                Row::Heading("October".into()),
                Row::Squares(5..7),
            ]
        );
        assert_eq!(grid.side, 126.);
        // Wider: five a row at most.
        let wide = Grid::new(&items, 1200.);
        assert_eq!(wide.rows[1].0, Row::Squares(0..5));
        // The squares on a screen: the first and the last item.
        let top = grid.rows[2].1;
        assert_eq!(grid.items_in(top, top + 10.), Some((3, 4)));
        assert_eq!(grid.items_in(0., grid.height), Some((0, 6)));
    }
}

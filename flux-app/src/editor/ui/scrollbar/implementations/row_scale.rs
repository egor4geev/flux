use crate::editor::ui::scrollbar::RowScale;

impl RowScale {
    /// The rows of a document `rows` long, `line_height` each, scrolled in a view `viewport` tall
    /// down to its last row at the top: as IntelliJ maps its error stripe — the scrollable height
    /// onto the track, never stretched (a document shorter than the track keeps its marks at their
    /// lines).
    pub(in crate::editor::ui::scrollbar) fn new(
        top: f32,
        len: f32,
        rows: usize,
        line_height: f32,
        viewport: f32,
    ) -> Self {
        let source = rows.saturating_sub(1) as f32 * line_height + viewport;
        let scale = if source <= len || source <= 0. {
            1.
        } else {
            len / source
        };
        Self {
            top,
            len,
            per_row: line_height * scale,
        }
    }

    pub(in crate::editor::ui::scrollbar) fn y(&self, row: usize) -> f32 {
        self.top + row as f32 * self.per_row
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_document_keeps_its_marks_at_their_lines() {
        // 10 lines of 20 px in a view of 300 px, but a lane of 800 px: the scrollable height
        // (9 × 20 + 300 = 480) is shorter than the track, so it isn't stretched.
        let scale = RowScale::new(0., 800., 10, 20., 300.);
        assert_eq!(scale.per_row, 20.);
        assert_eq!(scale.y(4), 80.);
    }

    #[test]
    fn a_long_document_maps_its_scrollable_height_onto_the_track() {
        // 1000 lines of 20 px, scrolled down to the last line at the top of a 500 px view:
        // 999 × 20 + 500 = 20480 px onto 512 px — 1/40.
        let scale = RowScale::new(10., 512., 1000, 20., 500.);
        assert_eq!(scale.per_row, 0.5);
        assert_eq!(scale.y(0), 10.);
        assert_eq!(scale.y(999), 10. + 499.5);
    }
}

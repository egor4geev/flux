//! Visual-line collapse threshold and measurement helpers for inter-agent mailbox messages.

use flux_base::markdown::{self, Block};

/// Maximum number of body text lines shown in a collapsed inter-agent message (excluding header).
pub(crate) const MAIL_PREVIEW_LINES: usize = 10;

/// Nominal line height (in logical pixels) for chat prose (`13.5px * phi ≈ 22px`).
pub(crate) const MAIL_LINE_HEIGHT: f32 = 22.;

/// Fast model-side check for whether a mailbox message already exceeds `max_lines` explicit visual
/// lines before layout wrapping is measured. Single long paragraphs that wrap past `max_lines` are
/// caught after the first layout pass by [`collapsed_height_for_text_boxes`].
pub(crate) fn mail_likely_exceeds_preview_lines(body: &str, max_lines: usize) -> bool {
    let blocks = markdown::parse_with_breaks(body);
    explicit_block_lines(&blocks) > max_lines
}

fn explicit_block_lines(blocks: &[Block]) -> usize {
    blocks.iter().map(block_lines).sum()
}

fn block_lines(block: &Block) -> usize {
    match block {
        Block::Paragraph(spans)
        | Block::Heading { spans, .. }
        | Block::Item { spans, .. }
        | Block::Quote(spans) => spans_line_count(spans),
        Block::Callout { title, blocks, .. } => {
            let title_lines = if title.is_empty() {
                0
            } else {
                spans_line_count(title)
            };
            title_lines + explicit_block_lines(blocks)
        }
        Block::Code(code) => code.text.split('\n').count().max(1),
        Block::Table(table) => 1 + table.rows.len(),
        Block::Rule => 0,
    }
}

fn spans_line_count(spans: &[markdown::Span]) -> usize {
    let mut breaks = 0usize;
    let mut non_empty = false;
    for span in spans {
        if span.style.hidden {
            continue;
        }
        if !span.text.is_empty() {
            non_empty = true;
            breaks += span.text.bytes().filter(|&b| b == b'\n').count();
        }
    }
    if non_empty { breaks + 1 } else { 0 }
}

/// Computes whether the laid-out text boxes `(top, height, line_height)` exceed `max_lines` visual
/// rows and, when they do, returns the exact pixel height from `body_top` to the bottom of the
/// `max_lines`-th visual row (never extending into row `max_lines + 1`).
pub(crate) fn collapsed_height_for_text_boxes(
    boxes: &[(f32, f32, f32)],
    body_top: f32,
    max_lines: usize,
) -> Option<f32> {
    if max_lines == 0 || boxes.is_empty() {
        return None;
    }
    let mut bands: Vec<(f32, f32)> = Vec::new();
    for &(top, height, line_height) in boxes {
        if height <= 0. {
            continue;
        }
        let lh = line_height.max(1.);
        let count = (height / lh).round().max(1.) as usize;
        for row in 0..count {
            let y0 = top + row as f32 * lh;
            let y1 = (y0 + lh).min(top + height.max(lh));
            bands.push((y0, y1));
        }
    }
    if bands.is_empty() {
        return None;
    }
    bands.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let mut rows: Vec<(f32, f32)> = Vec::with_capacity(bands.len());
    for (top, bottom) in bands {
        if let Some(last) = rows.last_mut() {
            let row_lh = (last.1 - last.0).max(bottom - top).max(1.);
            if (top - last.0).abs() < row_lh * 0.5 {
                last.0 = last.0.min(top);
                last.1 = last.1.max(bottom);
                continue;
            }
        }
        rows.push((top, bottom));
    }
    if rows.len() <= max_lines {
        return None;
    }
    let last_visible = rows[max_lines - 1];
    let first_hidden = rows[max_lines];
    let cut_y = if first_hidden.0 > last_visible.0 {
        last_visible.1.min(first_hidden.0)
    } else {
        last_visible.1
    };
    Some((cut_y - body_top).max(1.).round())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_line_boundary_is_exact_at_ten_and_eleven() {
        let ten = (1..=10)
            .map(|i| format!("Line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let eleven = (1..=11)
            .map(|i| format!("Line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!mail_likely_exceeds_preview_lines(&ten, MAIL_PREVIEW_LINES));
        assert!(mail_likely_exceeds_preview_lines(
            &eleven,
            MAIL_PREVIEW_LINES
        ));

        let ten_bullets = (1..=10)
            .map(|i| format!("- Item {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let eleven_bullets = (1..=11)
            .map(|i| format!("- Item {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!mail_likely_exceeds_preview_lines(
            &ten_bullets,
            MAIL_PREVIEW_LINES
        ));
        assert!(mail_likely_exceeds_preview_lines(
            &eleven_bullets,
            MAIL_PREVIEW_LINES
        ));
    }

    #[test]
    fn layout_measurement_handles_ten_vs_eleven_plain_and_wrapped_lines() {
        // Exactly 10 lines -> not collapsed.
        assert_eq!(
            collapsed_height_for_text_boxes(&[(100., 220., 22.)], 100., 10),
            None
        );
        // 11 lines -> collapsed to exact bottom of line 10 (220px).
        assert_eq!(
            collapsed_height_for_text_boxes(&[(100., 242., 22.)], 100., 10),
            Some(220.)
        );
        // Single long paragraph wrapping to 14 visual lines -> exact 10-line height.
        assert_eq!(
            collapsed_height_for_text_boxes(&[(50., 308., 22.)], 50., 10),
            Some(220.)
        );
        // Translation invariant when scrolled above or far below viewport.
        assert_eq!(
            collapsed_height_for_text_boxes(&[(-350., 308., 22.)], -350., 10),
            Some(220.)
        );
        assert_eq!(
            collapsed_height_for_text_boxes(&[(4200., 308., 22.)], 4200., 10),
            Some(220.)
        );
    }

    #[test]
    fn layout_measurement_handles_list_gaps_tables_and_mixed_markdown() {
        // 10 bullet items separated by 5px vertical gaps: total height 265px, still 10 lines!
        let ten_items: Vec<(f32, f32, f32)> =
            (0..10).map(|i| (10. + i as f32 * 27., 22., 22.)).collect();
        assert_eq!(collapsed_height_for_text_boxes(&ten_items, 10., 10), None);
        // 11 bullet items -> collapses cleanly right after item 10 (265px), before item 11 (270px).
        let eleven_items: Vec<(f32, f32, f32)> =
            (0..11).map(|i| (10. + i as f32 * 27., 22., 22.)).collect();
        assert_eq!(
            collapsed_height_for_text_boxes(&eleven_items, 10., 10),
            Some(265.)
        );

        // Table with 3 columns x 10 rows (30 boxes sharing 10 y coordinates) -> 10 rows, not collapsed.
        let mut table_boxes = Vec::new();
        for row in 0..10 {
            let y = 20. + row as f32 * 28.;
            table_boxes.push((y, 22., 22.));
            table_boxes.push((y, 22., 22.));
            table_boxes.push((y, 22., 22.));
        }
        assert_eq!(collapsed_height_for_text_boxes(&table_boxes, 20., 10), None);
        // Adding an 11th row collapses right after row 10.
        let y10 = 20. + 10. * 28.;
        table_boxes.push((y10, 22., 22.));
        table_boxes.push((y10, 22., 22.));
        assert_eq!(
            collapsed_height_for_text_boxes(&table_boxes, 20., 10),
            Some(9. * 28. + 22.)
        );

        // Heading (26px) + 7-line paragraph (154px) + 5-line code block (95px at 19px lh) = 13 lines.
        // Line 10 is line 2 of the code block.
        let mixed = vec![
            (0., 26., 26.),   // line 1
            (35., 154., 22.), // lines 2..=8
            (230., 95., 19.), // lines 9..=13 (line 10 ends at 230 + 38 = 268)
        ];
        assert_eq!(collapsed_height_for_text_boxes(&mixed, 0., 10), Some(268.));
    }
}

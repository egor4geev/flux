//! Justified row packing and date-section grouping for the virtualized gallery wall.

use crate::api::gallery::{GallerySort, SavedBoardSummary};
use crate::model::enums::gallery_date_group::GalleryDateGroup;
use crate::model::enums::gallery_wall_row::GalleryWallRow;
use crate::model::implementations::gallery_dates::{date_group, date_group_label, show_data_row};
use crate::model::structs::gallery_match::GalleryMatch;
use crate::model::structs::gallery_packed_card::GalleryPackedCard;
use crate::model::structs::gallery_wall_layout::GalleryWallLayout;

/// Minimum, default, and maximum card thumbnail row height in logical pixels (matches prototype).
pub const MIN_ROW_HEIGHT: f32 = 130.;
pub const DEFAULT_ROW_HEIGHT: f32 = 230.;
pub const MAX_ROW_HEIGHT: f32 = 460.;

/// Horizontal wall inset based on viewport width.
pub fn wall_pad_x(viewport_width: f32) -> f32 {
    if viewport_width <= 960. { 16. } else { 24. }
}

/// Clamps a requested card row height to `[MIN_ROW_HEIGHT, MAX_ROW_HEIGHT]`.
pub fn clamp_row_height(height: f32) -> f32 {
    height.round().clamp(MIN_ROW_HEIGHT, MAX_ROW_HEIGHT)
}

/// Builds virtualized wall rows (section headers + justified card lines) for `filtered`.
pub fn pack_wall(
    boards: &[SavedBoardSummary],
    filtered: &[GalleryMatch],
    sort: GallerySort,
    viewport_width: f32,
    target_height: f32,
    now_unix: i64,
) -> GalleryWallLayout {
    if filtered.is_empty() {
        return GalleryWallLayout::default();
    }
    let pad = wall_pad_x(viewport_width);
    let content_width = (viewport_width - pad * 2.).max(240.);
    let target_h = clamp_row_height(target_height);
    let gap = if target_h < 170. {
        14.
    } else if target_h < 280. {
        18.
    } else {
        22.
    };
    let row_gap = if target_h < 170. { 18. } else { 24. };

    let mut rows = Vec::new();
    let mut card_positions = vec![(0usize, 0usize); filtered.len()];

    if sort == GallerySort::Newest {
        pack_grouped(
            boards,
            filtered,
            content_width,
            target_h,
            gap,
            row_gap,
            now_unix,
            &mut rows,
            &mut card_positions,
        );
    } else {
        let all: Vec<usize> = (0..filtered.len()).collect();
        pack_lines(
            boards,
            filtered,
            &all,
            content_width,
            target_h,
            gap,
            row_gap,
            now_unix,
            &mut rows,
            &mut card_positions,
        );
    }

    GalleryWallLayout {
        rows,
        card_positions,
    }
}

#[allow(clippy::too_many_arguments)]
fn pack_grouped(
    boards: &[SavedBoardSummary],
    filtered: &[GalleryMatch],
    width: f32,
    target_h: f32,
    gap: f32,
    row_gap: f32,
    now_unix: i64,
    rows: &mut Vec<GalleryWallRow>,
    card_positions: &mut [(usize, usize)],
) {
    let mut sections: Vec<(GalleryDateGroup, Vec<usize>)> = Vec::new();
    for (filtered_idx, matched) in filtered.iter().enumerate() {
        let group = date_group(boards[matched.board_index].saved_at_unix, now_unix);
        if let Some((_, items)) = sections.last_mut().filter(|(g, _)| *g == group) {
            items.push(filtered_idx);
        } else {
            sections.push((group, vec![filtered_idx]));
        }
    }
    for (section_idx, (group, indices)) in sections.into_iter().enumerate() {
        rows.push(GalleryWallRow::SectionHeader {
            label: date_group_label(group, now_unix),
            count: indices.len(),
            first: section_idx == 0,
        });
        pack_lines(
            boards,
            filtered,
            &indices,
            width,
            target_h,
            gap,
            row_gap,
            now_unix,
            rows,
            card_positions,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn pack_lines(
    boards: &[SavedBoardSummary],
    filtered: &[GalleryMatch],
    indices: &[usize],
    width: f32,
    target_h: f32,
    gap: f32,
    row_gap: f32,
    now_unix: i64,
    rows: &mut Vec<GalleryWallRow>,
    card_positions: &mut [(usize, usize)],
) {
    let mut current: Vec<usize> = Vec::new();
    let mut sum_ar: f32 = 0.;

    for &filtered_idx in indices {
        let ar = boards[filtered[filtered_idx].board_index].aspect_ratio();
        let projected_w = (sum_ar + ar) * target_h + gap * current.len() as f32;
        if !current.is_empty() && projected_w > width {
            let h_prev = (width - gap * (current.len() - 1) as f32) / sum_ar;
            let h_next = (width - gap * current.len() as f32) / (sum_ar + ar);
            if (h_next - target_h).abs() < (h_prev - target_h).abs()
                && h_next >= MIN_ROW_HEIGHT * 0.8
            {
                current.push(filtered_idx);
                sum_ar += ar;
                flush_line(
                    boards,
                    filtered,
                    &mut current,
                    &mut sum_ar,
                    width,
                    target_h,
                    gap,
                    row_gap,
                    now_unix,
                    false,
                    rows,
                    card_positions,
                );
                continue;
            }
            flush_line(
                boards,
                filtered,
                &mut current,
                &mut sum_ar,
                width,
                target_h,
                gap,
                row_gap,
                now_unix,
                false,
                rows,
                card_positions,
            );
        }
        current.push(filtered_idx);
        sum_ar += ar;
    }
    flush_line(
        boards,
        filtered,
        &mut current,
        &mut sum_ar,
        width,
        target_h,
        gap,
        row_gap,
        now_unix,
        true,
        rows,
        card_positions,
    );
}

#[allow(clippy::too_many_arguments)]
fn flush_line(
    boards: &[SavedBoardSummary],
    filtered: &[GalleryMatch],
    current: &mut Vec<usize>,
    sum_ar: &mut f32,
    width: f32,
    target_h: f32,
    gap: f32,
    row_gap: f32,
    now_unix: i64,
    is_last: bool,
    rows: &mut Vec<GalleryWallRow>,
    card_positions: &mut [(usize, usize)],
) {
    if current.is_empty() {
        return;
    }
    let gaps_w = gap * current.len().saturating_sub(1) as f32;
    let avail = (width - gaps_w).max(80.);
    let full_h = avail / (*sum_ar).max(0.1);
    let nat_w = *sum_ar * target_h + gaps_w;
    let stretch = current.len() > 1
        && ((!is_last && full_h <= target_h * 1.35) || (is_last && nat_w >= width * 0.92));
    let line_h = if stretch {
        full_h.round()
    } else {
        target_h.min(full_h).round()
    }
    .max(60.);

    let row_index = rows.len();
    let mut items = Vec::with_capacity(current.len());
    let mut x = 0.0f32;
    let mut has_data = false;
    let mut has_snippet = false;

    for (col_idx, &filtered_idx) in current.iter().enumerate() {
        let matched = &filtered[filtered_idx];
        let board = &boards[matched.board_index];
        has_data |= show_data_row(board.saved_at_unix, board.data_at_unix, now_unix);
        has_snippet |= matched.snippet.is_some();

        let is_end = stretch && col_idx + 1 == current.len();
        let card_w = if is_end {
            (width - x).max(60.).floor()
        } else {
            (line_h * board.aspect_ratio()).round().max(60.)
        };
        card_positions[filtered_idx] = (row_index, col_idx);
        items.push(GalleryPackedCard {
            filtered_index: filtered_idx,
            width: card_w,
            thumb_height: line_h,
        });
        x += card_w + gap;
    }

    rows.push(GalleryWallRow::CardLine {
        items,
        thumb_height: line_h,
        has_data,
        has_snippet,
        gap,
        row_gap,
    });
    current.clear();
    *sum_ar = 0.;
}

/// Computes the target `filtered_index` when pressing Up (`delta = -1`) or Down (`delta = 1`)
/// in the packed wall layout, preserving horizontal column position across rows.
pub fn step_wall_vertical(layout: &GalleryWallLayout, current: usize, delta: isize) -> usize {
    let Some(&(row_idx, col_idx)) = layout.card_positions.get(current) else {
        return 0;
    };
    let mut cursor = row_idx as isize + delta;
    while cursor >= 0 && (cursor as usize) < layout.rows.len() {
        if let GalleryWallRow::CardLine { items, .. } = &layout.rows[cursor as usize]
            && !items.is_empty()
        {
            let target_col = col_idx.min(items.len() - 1);
            return items[target_col].filtered_index;
        }
        cursor += delta;
    }
    current
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_boards(count: usize, now: i64) -> Vec<SavedBoardSummary> {
        (0..count)
            .map(|i| {
                SavedBoardSummary::new(
                    format!("b-{i}"),
                    format!("Board {i}"),
                    None,
                    "flux",
                    now - (i as i64) * 3_600,
                    None,
                    "",
                    None,
                )
                .with_aspect_size(if i % 5 == 0 { 390 } else { 960 }, 680)
            })
            .collect()
    }

    #[test]
    fn packs_200_boards_into_justified_rows_within_width_bounds() {
        let now = 1_798_286_400; // 2026-12-26 12:00 UTC
        let boards = make_boards(200, now);
        let filtered: Vec<GalleryMatch> = (0..boards.len())
            .map(|board_index| GalleryMatch {
                board_index,
                title_match: None,
                snippet: None,
            })
            .collect();

        let layout = pack_wall(&boards, &filtered, GallerySort::Newest, 1100., 230., now);
        assert_eq!(layout.card_positions.len(), 200);
        let total_cards: usize = layout
            .rows
            .iter()
            .map(|r| match r {
                GalleryWallRow::SectionHeader { .. } => 0,
                GalleryWallRow::CardLine { items, .. } => items.len(),
            })
            .sum();
        assert_eq!(total_cards, 200);

        let content_w = 1100. - wall_pad_x(1100.) * 2.;
        for row in &layout.rows {
            if let GalleryWallRow::CardLine { items, gap, .. } = row {
                let row_w: f32 =
                    items.iter().map(|c| c.width).sum::<f32>() + gap * (items.len() - 1) as f32;
                assert!(
                    row_w <= content_w + 2.,
                    "row overflowed: {row_w} > {content_w}"
                );
            }
        }
    }

    #[test]
    fn vertical_keyboard_navigation_crosses_section_headers() {
        let now = 1_798_286_400;
        let boards = make_boards(12, now);
        let filtered: Vec<GalleryMatch> = (0..boards.len())
            .map(|board_index| GalleryMatch {
                board_index,
                title_match: None,
                snippet: None,
            })
            .collect();
        let layout = pack_wall(&boards, &filtered, GallerySort::Newest, 900., 220., now);
        let down = step_wall_vertical(&layout, 0, 1);
        assert!(down > 0);
        assert_eq!(step_wall_vertical(&layout, down, -1), 0);
    }
}

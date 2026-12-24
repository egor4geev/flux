//! Which folders fit.

use std::ops::Range;

/// The folders to leave out — in the middle, an "…" of the width `gap` stands for them — so that the
/// rest take at most `room`. `widths` — of each folder with its "›". The first folder and those next
/// to the file say the most: the first goes only when nothing else is left to leave out.
pub(super) fn left_out(widths: &[f32], gap: f32, room: f32) -> Range<usize> {
    let all: f32 = widths.iter().sum();
    if all <= room || widths.is_empty() {
        return 0..0;
    }
    let mut taken = all + gap;
    for end in 2..=widths.len() {
        taken -= widths[end - 1];
        if taken <= room {
            return 1..end;
        }
    }
    0..widths.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_go_from_the_middle() {
        let widths = [30., 40., 50., 60.];
        assert_eq!(left_out(&widths, 10., 180.), 0..0);
        // Without the second one: 30 + 10 + 50 + 60.
        assert_eq!(left_out(&widths, 10., 150.), 1..2);
        assert_eq!(left_out(&widths, 10., 149.), 1..3);
        assert_eq!(left_out(&widths, 10., 40.), 1..4);
        // Not even the first: the "…" stands for the whole way.
        assert_eq!(left_out(&widths, 10., 39.), 0..4);
        assert_eq!(left_out(&[80.], 10., 20.), 0..1);
        assert_eq!(left_out(&[], 10., 0.), 0..0);
    }
}

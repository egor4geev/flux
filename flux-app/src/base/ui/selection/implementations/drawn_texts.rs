//! The texts drawn in a frame and the selection painted over them.

use std::ops::Range;

use gpui::{Hsla, TextRun};

/// `runs` with `range` on `color`'s background.
pub(in crate::base::ui::selection) fn paint(
    runs: Vec<TextRun>,
    range: Range<usize>,
    color: Hsla,
) -> Vec<TextRun> {
    let mut out = Vec::with_capacity(runs.len() + 2);
    let mut start = 0;
    for run in runs {
        let end = start + run.len;
        let mut at = start;
        for (from, to, inside) in [
            (start, range.start.clamp(start, end), false),
            (
                range.start.clamp(start, end),
                range.end.clamp(start, end),
                true,
            ),
            (range.end.clamp(start, end), end, false),
        ] {
            if to > from {
                let mut piece = run.clone();
                piece.len = to - from;
                if inside {
                    piece.background_color = Some(color);
                }
                out.push(piece);
                at = to;
            }
        }
        debug_assert_eq!(at, end);
        start = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_split_around_the_selection() {
        let run = |len| TextRun {
            len,
            font: gpui::font(crate::base::theme::UI_FONT),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let color = gpui::red();
        let painted = paint(vec![run(4), run(6)], 2..7, color);
        let shape: Vec<_> = painted
            .iter()
            .map(|run| (run.len, run.background_color.is_some()))
            .collect();
        assert_eq!(
            shape,
            [(2, false), (2, true), (3, true), (3, false)].to_vec()
        );
    }
}

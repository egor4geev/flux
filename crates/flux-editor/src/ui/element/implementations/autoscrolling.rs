//! Where the view goes for a row to be seen.

use flux_base::theme;

use crate::Autoscroll;

/// The scroll of a view `height` tall, now at `y`, for the row at `top`: ordinary movement keeps the
/// row in the viewport with a margin of a few rows, a jump puts one that is out of view in the middle.
pub(in crate::ui::element) fn vertical_autoscroll(
    autoscroll: Option<Autoscroll>,
    top: f32,
    height: f32,
    y: f32,
) -> f32 {
    let row = theme::line_height();
    let middle = top - (height - row) / 2.;
    match autoscroll {
        Some(Autoscroll::Fit) => {
            let margin = (theme::SCROLL_MARGIN_LINES as f32 * row)
                .min((height - row) / 2.)
                .max(0.);
            if top - margin < y {
                top - margin
            } else if top + row + margin > y + height {
                top + row + margin - height
            } else {
                y
            }
        }
        Some(Autoscroll::Center | Autoscroll::Execution) if top < y || top + row > y + height => {
            middle
        }
        // In the middle, but with a whole top row: the preview doesn't start with a clipped row.
        Some(Autoscroll::Middle) => (middle / row).round() * row,
        Some(Autoscroll::Center | Autoscroll::Execution) | None => y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_in_view_stays_where_it_is() {
        let row = theme::line_height();
        let height = row * 20.;
        for jump in [Autoscroll::Center, Autoscroll::Execution] {
            let to = |line: f32| vertical_autoscroll(Some(jump), line * row, height, row * 10.);
            assert_eq!(to(10.), row * 10.);
            assert_eq!(to(29.), row * 10.);
            // Out of view: to the middle.
            assert_eq!(to(100.), row * 100. - row * 9.5);
            assert_eq!(to(2.), row * 2. - row * 9.5);
        }
        assert_eq!(vertical_autoscroll(None, 0., height, row), row);
    }
}

//! Where the panes and the strips between them are.

use crate::model::merge::Pane;
use crate::ui::merge::structs::columns::Columns;

/// The strips between the panes.
pub(in crate::ui::merge) const STRIP: f32 = 44.;

/// The result is a little wider than a side.
const RESULT: f32 = 1.08;

impl Columns {
    pub(in crate::ui::merge) fn new(width: f32) -> Self {
        let side = ((width - 2. * STRIP).max(0.) / (2. + RESULT)).floor();
        Self {
            side,
            result: (width - 2. * STRIP - 2. * side).max(0.),
        }
    }

    /// The left edge of a pane and its width.
    pub(in crate::ui::merge) fn of(&self, pane: Pane) -> (f32, f32) {
        match pane {
            Pane::Left => (0., self.side),
            Pane::Result => (self.side + STRIP, self.result),
            Pane::Right => (self.side + self.result + 2. * STRIP, self.side),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panes_fill_the_window_and_the_result_is_wider() {
        for width in [700., 1000., 1183.] {
            let columns = Columns::new(width);
            let [left, result, right] = Pane::ALL.map(|pane| columns.of(pane));
            assert_eq!(left.0 + left.1 + STRIP, result.0);
            assert_eq!(result.0 + result.1 + STRIP, right.0);
            assert!((right.0 + right.1 - width).abs() < 0.01);
            assert!(result.1 > left.1 && left.1 == right.1);
        }
        // A window too narrow for anything doesn't make negative widths.
        assert_eq!(Columns::new(40.).of(Pane::Left).1, 0.);
    }
}

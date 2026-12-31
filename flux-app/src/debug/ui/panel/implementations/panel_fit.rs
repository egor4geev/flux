use crate::debug::ui::panel::PanelFit;

/// The parts take turns in a panel narrower than this.
const COLUMNS: f32 = 820.;

const ADAPTER: f32 = 560.;

const WORD: f32 = 470.;

/// The calls are no narrower than this, and leave the values as much as they need.
const LEFT_MIN: f32 = 215.;
const RIGHT_MIN: f32 = 360.;

impl PanelFit {
    pub(in crate::debug::ui::panel) fn of(width: f32) -> Self {
        Self {
            columns: width >= COLUMNS,
            title: width >= COLUMNS,
            adapter: width >= ADAPTER,
            word: width >= WORD,
        }
    }

    /// How wide the left column is with `share` of a panel `width` wide.
    pub(in crate::debug::ui::panel) fn left_width(width: f32, share: f32) -> f32 {
        let most = (width - RIGHT_MIN).max(LEFT_MIN);
        (width * share).clamp(LEFT_MIN, most)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calls_keep_their_least_width_and_leave_some_to_the_values() {
        assert_eq!(PanelFit::left_width(1000., 0.36), 360.);
        assert_eq!(PanelFit::left_width(1000., 0.05), 215.);
        assert_eq!(PanelFit::left_width(1000., 0.95), 640.);
        assert_eq!(PanelFit::left_width(400., 0.5), 215.);
    }

    #[test]
    fn a_narrowing_panel_loses_the_columns_first_and_the_words_next() {
        let fit = [1200., 819., 559., 400.].map(|width| {
            let fit = PanelFit::of(width);
            (fit.columns, fit.adapter, fit.word)
        });
        assert_eq!(
            fit,
            [
                (true, true, true),
                (false, true, true),
                (false, false, true),
                (false, false, false),
            ]
        );
    }
}

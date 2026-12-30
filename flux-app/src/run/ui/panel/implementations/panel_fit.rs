use crate::run::ui::panel::PanelFit;

/// The list and the output take turns in a panel narrower than this, and the words of the header go.
const COLUMNS: f32 = 820.;

/// What is not about passing and failing goes from the header next.
const DETAILS: f32 = 560.;

/// Then all of the counts: the buttons and a tab need the room, and the list tells the same.
const COUNTS: f32 = 340.;

/// The words of the buttons over the output need this much of it.
const WIDE_BAR: f32 = 480.;

/// The filters, and the search with its hint, side by side.
const WHOLE_HINT: f32 = 380.;

/// The list is no narrower than this, and leaves the output as much as it needs.
const LIST_MIN: f32 = 240.;
const OUTPUT_MIN: f32 = 360.;

impl PanelFit {
    /// For a panel `width` wide whose list has `share` of it.
    pub(in crate::run::ui::panel) fn of(width: f32, share: f32) -> Self {
        let columns = width >= COLUMNS;
        let list = if columns {
            Self::list_width(width, share)
        } else {
            0.
        };
        Self {
            columns,
            counts: width >= COUNTS,
            details: width >= DETAILS,
            wide_bar: width - list >= WIDE_BAR,
            whole_hint: if columns { list } else { width } >= WHOLE_HINT,
        }
    }

    /// How wide the list is with `share` of a panel `width` wide.
    pub(in crate::run::ui::panel) fn list_width(width: f32, share: f32) -> f32 {
        let most = (width - OUTPUT_MIN).max(LIST_MIN);
        (width * share).clamp(LIST_MIN, most)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrowing_panel_loses_words_first_and_the_details_next() {
        let sizes = [1200., 819., 559., 300.].map(|width| {
            let fit = PanelFit::of(width, 0.39);
            (fit.columns, fit.details, fit.counts)
        });
        assert_eq!(
            sizes,
            [
                (true, true, true),
                (false, true, true),
                (false, false, true),
                (false, false, false),
            ]
        );
    }

    #[test]
    fn a_wide_list_takes_the_words_from_the_buttons_over_the_output() {
        assert!(PanelFit::of(1000., 0.39).wide_bar);
        assert!(!PanelFit::of(1000., 0.6).wide_bar);
    }

    #[test]
    fn the_list_keeps_its_least_width_and_leaves_some_to_the_output() {
        assert_eq!(PanelFit::list_width(1000., 0.39), 390.);
        assert_eq!(PanelFit::list_width(1000., 0.05), 240.);
        assert_eq!(PanelFit::list_width(1000., 0.95), 640.);
        assert_eq!(PanelFit::list_width(400., 0.5), 240.);
    }
}

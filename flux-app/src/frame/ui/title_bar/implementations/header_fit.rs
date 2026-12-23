use crate::frame::ui::title_bar::HeaderFit;

/// Wider than this, the field has the middle of the window to itself.
const CENTERED: f32 = 1250.;

/// The field is this share of the window, up to [`FIELD_MAX`].
const FIELD_SHARE: f32 = 0.29;
const FIELD_MAX: f32 = 440.;

/// Next to the buttons it is no wider than this.
const FIELD_ASIDE: f32 = 300.;

/// A field shorter than this is a button instead, and it leaves the names this much.
const FIELD_LEAST: f32 = 170.;
const FIELD_LEAVES: f32 = 180.;

/// The search as a button.
const FIELD_BUTTON: f32 = 36.;

/// Narrower than this, the field doesn't name its keys.
const KEYS_FROM: f32 = 950.;

/// What is always there: the mark, the icons and arrows of the project and the branch with its
/// counts, five buttons, the gaps.
const CONTROLS: f32 = 352.;

/// The names together are shown in no less than this, the project's alone — than this.
const BOTH_NAMES: f32 = 130.;
const PROJECT_NAME: f32 = 50.;

/// The project's part of the place of both names.
const PROJECT_SHARE: f32 = 0.45;

const PROJECT_MAX: f32 = 220.;
const BRANCH_MAX: f32 = 260.;

impl HeaderFit {
    /// For a window of this width whose own buttons, and whatever else comes and goes in the bar,
    /// take `taken`.
    pub fn new(width: f32, taken: f32) -> Self {
        let centered = width > CENTERED;
        let free = width - taken - CONTROLS;
        let search = (width * FIELD_SHARE)
            .min(if centered { FIELD_MAX } else { FIELD_ASIDE })
            .min(free - FIELD_LEAVES);
        let search = (search >= FIELD_LEAST).then_some(search);
        let names = free - search.unwrap_or(FIELD_BUTTON);
        let both = names >= BOTH_NAMES;
        let project = if both { names * PROJECT_SHARE } else { names };
        Self {
            search,
            centered,
            keys: width >= KEYS_FROM,
            project: (names >= PROJECT_NAME).then(|| project.min(PROJECT_MAX)),
            branch: both.then(|| (names * (1. - PROJECT_SHARE)).min(BRANCH_MAX)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The traffic lights and the margin at the right.
    const MAC: f32 = 90.;

    #[test]
    fn the_field_is_in_the_middle_of_a_wide_window_only() {
        let wide = HeaderFit::new(1700., MAC);
        assert!(wide.centered && wide.keys);
        assert_eq!(wide.search, Some(440.));
        let usual = HeaderFit::new(1240., MAC);
        assert!(!usual.centered && usual.keys);
        assert_eq!(usual.search, Some(300.));
    }

    #[test]
    fn a_narrow_window_loses_the_keys_the_field_and_then_the_names() {
        let shown = |width| {
            let fit = HeaderFit::new(width, MAC);
            (
                fit.keys,
                fit.search.is_some(),
                fit.branch.is_some(),
                fit.project.is_some(),
            )
        };
        assert_eq!(shown(1000.), (true, true, true, true));
        assert_eq!(shown(900.), (false, true, true, true));
        assert_eq!(shown(700.), (false, false, true, true));
        assert_eq!(shown(560.), (false, false, false, true));
        assert_eq!(shown(420.), (false, false, false, false));
    }

    #[test]
    fn everything_fits_together() {
        for taken in [MAC, 190.] {
            for width in (600..2000).step_by(10) {
                let width = width as f32;
                let fit = HeaderFit::new(width, taken);
                let names = fit.project.unwrap_or(0.) + fit.branch.unwrap_or(0.);
                let search = fit.search.unwrap_or(FIELD_BUTTON);
                assert!(
                    taken + CONTROLS + names + search <= width + 0.01,
                    "{width}: {fit:?}"
                );
            }
        }
    }
}

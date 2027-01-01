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

/// Fixed chrome inside the Run capsule in Idle state: language icon (13) + chevron (10) +
/// selector padding/gaps (24) + divider (5) + Play button (24) + capsule padding/border (8).
const RUN_CAPSULE_BASE_CHROME: f32 = 84.;
const RUN_NAME_WIDE: f32 = 164.;
const RUN_NAME_NARROW: f32 = 112.;
const RUN_NAME_NARROW_WITH_STATUS: f32 = 88.;
const RUN_NARROW_BELOW: f32 = 960.;
/// Chrome saved when the branch chip is hidden completely in a narrow window.
const BRANCH_CHIP_CHROME: f32 = 44.;

/// The names together are shown in no less than this, the project's alone — than this.
const BOTH_NAMES: f32 = 130.;
const PROJECT_NAME: f32 = 50.;

/// The project's part of the place of both names.
const PROJECT_SHARE: f32 = 0.45;

const PROJECT_MAX: f32 = 220.;
const BRANCH_MAX: f32 = 260.;

impl HeaderFit {
    /// Extra capsule width for status pills and additional action buttons beyond Idle.
    pub const RUN_EXTRA_IDLE: f32 = 0.;
    pub const RUN_EXTRA_ERROR: f32 = 56.;
    pub const RUN_EXTRA_BUILDING: f32 = 78.;
    pub const RUN_EXTRA_RUNNING: f32 = 86.;
    /// The bug beside ▶.
    pub const RUN_EXTRA_BUG: f32 = 26.;
    /// The configuration is debugged: its pill and up to three buttons.
    pub const RUN_EXTRA_DEBUGGED: f32 = 126.;
    pub const RUN_EXTRA_PAUSED: f32 = 146.;

    /// For a window of this width whose own buttons, and whatever else comes and goes in the bar,
    /// take `taken`.
    #[cfg(test)]
    pub fn new(width: f32, taken: f32) -> Self {
        Self::with_run(width, taken, None)
    }

    /// Computes title bar item widths accounting for the Run capsule when `run_extra` is `Some`
    /// (`RUN_EXTRA_IDLE`, `RUN_EXTRA_BUILDING`, `RUN_EXTRA_RUNNING`, `RUN_EXTRA_ERROR`; those
    /// of debugging).
    /// In narrow windows (e.g. `720×620`), the branch chip hides and search collapses to an icon
    /// button first so the Run capsule stays visible without overflowing.
    pub fn with_run(width: f32, taken: f32, run_extra: Option<f32>) -> Self {
        let has_run = run_extra.is_some();
        let extra = run_extra.unwrap_or(0.);
        let narrow = width < RUN_NARROW_BELOW;
        let base_name_max = if !narrow {
            RUN_NAME_WIDE
        } else if extra > 0. {
            RUN_NAME_NARROW_WITH_STATUS
        } else {
            RUN_NAME_NARROW
        };
        let room_for_name = width
            - taken
            - (CONTROLS - BRANCH_CHIP_CHROME)
            - FIELD_BUTTON
            - RUN_CAPSULE_BASE_CHROME
            - extra;
        let run_name_max = if has_run {
            base_name_max.min(room_for_name.max(0.))
        } else {
            base_name_max
        };
        let run_reserve = if has_run {
            run_name_max + RUN_CAPSULE_BASE_CHROME + extra
        } else {
            0.
        };
        let centered = width > CENTERED && !has_run;
        let free = width - taken - CONTROLS - run_reserve;
        let search = (width * FIELD_SHARE)
            .min(if centered { FIELD_MAX } else { FIELD_ASIDE })
            .min(free - FIELD_LEAVES);
        let search = (search >= FIELD_LEAST).then_some(search);
        let names = free - search.unwrap_or(FIELD_BUTTON);
        let both = names >= BOTH_NAMES;
        let show_branch = !has_run || both;
        let project_room = if show_branch {
            names
        } else {
            names + BRANCH_CHIP_CHROME
        };
        let project = if both {
            names * PROJECT_SHARE
        } else {
            project_room
        };
        Self {
            search,
            centered,
            keys: width >= KEYS_FROM,
            project: (project_room >= PROJECT_NAME).then(|| project.min(PROJECT_MAX)),
            branch: both.then(|| (names * (1. - PROJECT_SHARE)).min(BRANCH_MAX)),
            show_branch,
            run_name_max,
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
    fn narrow_window_with_run_hides_branch_and_collapses_search() {
        let fit = HeaderFit::with_run(720., MAC, Some(HeaderFit::RUN_EXTRA_IDLE));
        assert!(!fit.show_branch);
        assert!(fit.branch.is_none());
        assert!(fit.search.is_none());
        assert!(fit.project.is_some());
        assert_eq!(fit.run_name_max, RUN_NAME_NARROW);
    }

    #[test]
    fn run_states_with_long_names_fit_within_window_width() {
        for extra in [
            HeaderFit::RUN_EXTRA_IDLE,
            HeaderFit::RUN_EXTRA_ERROR,
            HeaderFit::RUN_EXTRA_BUILDING,
            HeaderFit::RUN_EXTRA_RUNNING,
            HeaderFit::RUN_EXTRA_ERROR + HeaderFit::RUN_EXTRA_BUG,
            HeaderFit::RUN_EXTRA_DEBUGGED,
            HeaderFit::RUN_EXTRA_PAUSED,
        ] {
            for width in [720., 840., 960., 1240., 1600.] {
                let fit = HeaderFit::with_run(width, MAC, Some(extra));
                let controls = if fit.show_branch {
                    CONTROLS
                } else {
                    CONTROLS - BRANCH_CHIP_CHROME
                };
                let capsule = fit.run_name_max + RUN_CAPSULE_BASE_CHROME + extra;
                let names = fit.project.unwrap_or(0.) + fit.branch.unwrap_or(0.);
                let search = fit.search.unwrap_or(FIELD_BUTTON);
                assert!(
                    MAC + controls + capsule + names + search <= width + 0.01,
                    "overflow at width={width}, extra={extra}: {fit:?}"
                );
            }
        }
    }

    #[test]
    fn tight_window_drops_run_name_to_keep_play_visible() {
        // 720×620 at 200% UI scale has a 360 pt logical width.
        for extra in [
            HeaderFit::RUN_EXTRA_IDLE,
            HeaderFit::RUN_EXTRA_ERROR,
            HeaderFit::RUN_EXTRA_BUILDING,
            HeaderFit::RUN_EXTRA_RUNNING,
            HeaderFit::RUN_EXTRA_ERROR + HeaderFit::RUN_EXTRA_BUG,
            HeaderFit::RUN_EXTRA_DEBUGGED,
            HeaderFit::RUN_EXTRA_PAUSED,
        ] {
            let fit = HeaderFit::with_run(360., MAC, Some(extra));
            assert_eq!(fit.run_name_max, 0., "extra={extra}");
            assert!(!fit.show_branch);
            assert!(fit.search.is_none());
        }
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

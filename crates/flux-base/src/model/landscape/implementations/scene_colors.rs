use crate::model::landscape::{DayPeriod, SceneColors};
use crate::settings::LandscapeScene;

/// Sky, haze and five ridges.
type Paint = [u32; 7];

/// A day of each place has its own colors…
const DAYS: [Paint; 5] = [
    [
        0xe4eef9, 0xf8fcff, 0xd4e4f3, 0xb6cfe7, 0x95b7da, 0x789fc6, 0x587fad,
    ],
    [
        0xd9ecf4, 0xf8fcfc, 0xc6e1e9, 0xa4c9d6, 0x7daabe, 0x53849d, 0x36627b,
    ],
    [
        0xe3efec, 0xfcfbef, 0xd1e5d9, 0xabcac1, 0x88aba4, 0x578982, 0x356763,
    ],
    [
        0xf4ebef, 0xfff8ed, 0xebdbdf, 0xd5bbca, 0xa5a9c5, 0x828cb1, 0x586c93,
    ],
    [
        0xe8eaf2, 0xfff6e5, 0xd4d7e2, 0xbabfd1, 0x999fba, 0x766f88, 0x4d546e,
    ],
];
/// …the light of a morning, an evening and a night is the same everywhere.
const MORNING: Paint = [
    0xf8eadd, 0xfff6d8, 0xf8debb, 0xe6c6ab, 0xbbb1ae, 0x8895a4, 0x576d89,
];
const EVENING: Paint = [
    0xefd7d6, 0xffefd4, 0xffc49b, 0xed9d83, 0xbe7c82, 0x865f7b, 0x544e70,
];
const NIGHT: Paint = [
    0x182441, 0x637d9e, 0x596f99, 0x425c86, 0x2e496e, 0x233854, 0x14273d,
];
/// A dark theme keeps the light of the hour and lowers it.
const DARK_MORNING: Paint = [
    0x38333b, 0x926f5c, 0x795b56, 0x5d4947, 0x493d42, 0x343541, 0x252b35,
];
const DARK_DAY: Paint = [
    0x252f42, 0x466481, 0x436182, 0x385372, 0x2e425c, 0x233750, 0x192b41,
];
const DARK_EVENING: Paint = [
    0x372b45, 0xb36661, 0x92535c, 0x754a61, 0x513b58, 0x3a2f49, 0x232438,
];

impl SceneColors {
    pub fn of(scene: LandscapeScene, period: DayPeriod, dark: bool) -> Self {
        let paint = match (period, dark) {
            (DayPeriod::Morning, false) => MORNING,
            (DayPeriod::Day, false) => DAYS[scene_index(scene)],
            (DayPeriod::Evening, false) => EVENING,
            (DayPeriod::Morning, true) => DARK_MORNING,
            (DayPeriod::Day, true) => DARK_DAY,
            (DayPeriod::Evening, true) => DARK_EVENING,
            (DayPeriod::Night, _) => NIGHT,
        };
        let snow = match (dark, period) {
            (true, DayPeriod::Evening) => 0xe7af98,
            (true, DayPeriod::Morning) => 0xead5b4,
            (true, _) => 0xc3d6ef,
            (false, DayPeriod::Morning | DayPeriod::Evening) => 0xfff5d9,
            (false, _) => 0xffffff,
        };
        let [sky, haze, ridges @ ..] = paint;
        Self {
            sky,
            haze,
            ridges,
            snow,
        }
    }
}

/// The scene's place in the tables; "no picture" is never painted.
pub(in crate::model::landscape) fn scene_index(scene: LandscapeScene) -> usize {
    LandscapeScene::ALL
        .iter()
        .position(|known| *known == scene)
        .unwrap_or(0)
        .min(DAYS.len() - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_and_a_time_change_the_colors_but_the_night() {
        let alps = LandscapeScene::Alps;
        let day = SceneColors::of(alps, DayPeriod::Day, false);
        assert_ne!(day, SceneColors::of(alps, DayPeriod::Day, true));
        assert_ne!(day, SceneColors::of(alps, DayPeriod::Morning, false));
        assert_ne!(
            day,
            SceneColors::of(LandscapeScene::Fjords, DayPeriod::Day, false)
        );
        assert_eq!(
            SceneColors::of(alps, DayPeriod::Night, false).ridges,
            SceneColors::of(alps, DayPeriod::Night, true).ridges
        );
    }
}

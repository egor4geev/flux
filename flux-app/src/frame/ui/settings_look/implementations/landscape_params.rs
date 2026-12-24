//! The parameters of Settings → Landscape.

use gpui::App;

use crate::base::motion;
use crate::base::params::{Choice, Control, Param};
use crate::base::settings::{self, LandscapeScene, LandscapeSettings, LandscapeTime};
use crate::i18n::tr;

pub(in crate::frame::ui::settings_look) const SCENE: &str = "landscape.scene";

pub(in crate::frame::ui::settings_look) const TIME: &str = "landscape.time";

pub(in crate::frame::ui::settings_look) const SCENES: [LandscapeScene; 6] = [
    LandscapeScene::Alps,
    LandscapeScene::Fjords,
    LandscapeScene::Forest,
    LandscapeScene::Fuji,
    LandscapeScene::Kamchatka,
    LandscapeScene::Off,
];

/// The times of day with the hours the clock has them at.
pub(in crate::frame::ui::settings_look) const TIMES: [(LandscapeTime, &str); 5] = [
    (LandscapeTime::Morning, "05:00–09:00"),
    (LandscapeTime::Day, "09:00–17:00"),
    (LandscapeTime::Evening, "17:00–21:00"),
    (LandscapeTime::Night, "21:00–05:00"),
    (LandscapeTime::Auto, ""),
];

pub(in crate::frame::ui::settings_look) fn scene_name(scene: LandscapeScene) -> &'static str {
    match scene {
        LandscapeScene::Alps => tr("Alps"),
        LandscapeScene::Fjords => tr("Fjords"),
        LandscapeScene::Forest => tr("Conifer forest"),
        LandscapeScene::Fuji => tr("Fuji"),
        LandscapeScene::Kamchatka => tr("Kamchatka"),
        LandscapeScene::Off => tr("No picture"),
    }
}

pub(in crate::frame::ui::settings_look) fn time_name(time: LandscapeTime) -> &'static str {
    match time {
        LandscapeTime::Auto => tr("Auto"),
        LandscapeTime::Morning => tr("Morning"),
        LandscapeTime::Day => tr("Day"),
        LandscapeTime::Evening => tr("Evening"),
        LandscapeTime::Night => tr("Night"),
    }
}

/// The scene, its time of day and its motion.
pub(in crate::frame::ui) fn landscape_params(cx: &App) -> Vec<Param> {
    params(
        settings::landscape(cx),
        motion::reduce_motion(),
        settings::animations(cx),
    )
}

/// Without a scene there is neither the time nor the motion.
fn params(kept: LandscapeSettings, reduced: bool, animations: bool) -> Vec<Param> {
    let default = LandscapeSettings::default();
    let scenes = SCENES
        .into_iter()
        .map(|scene| Choice::new(scene.key(), scene_name(scene)))
        .collect();
    let mut params = vec![
        Param::new(
            SCENE,
            tr("Landscape"),
            Control::Own(scenes),
            kept.scene.key(),
            default.scene.key(),
            |value, _, cx| {
                if let Some(scene) = value.as_str().and_then(LandscapeScene::from_key) {
                    change(cx, |landscape| landscape.scene = scene);
                }
            },
        )
        .heading(tr("Landscape"))
        .hint(tr(
            "The picture behind the start page and the empty screens.",
        ))
        .words(tr("mountains background wallpaper")),
    ];
    if kept.scene == LandscapeScene::Off {
        return params;
    }
    let times = TIMES
        .into_iter()
        .map(|(time, hours)| Choice::new(time.key(), time_name(time)).detail(hours))
        .collect();
    params.push(
        Param::new(
            TIME,
            tr("Time of day"),
            Control::Own(times),
            kept.time.key(),
            default.time.key(),
            |value, _, cx| {
                if let Some(time) = value.as_str().and_then(LandscapeTime::from_key) {
                    change(cx, |landscape| landscape.time = time);
                }
            },
        )
        .heading(tr("Time of day"))
        .hint(tr("The light of the picture."))
        .words(tr("mountains background wallpaper")),
    );
    let hint = match (reduced, animations) {
        (true, _) => tr("Motion is reduced in the system’s settings: the picture stays still."),
        (_, false) => tr("Animations are off: the picture stays still."),
        _ => tr("Off, the picture stays still."),
    };
    params.push(
        Param::switch(
            "landscape.motion",
            tr("Birds and drifting layers"),
            kept.motion,
            default.motion,
            |on, _, cx| change(cx, |landscape| landscape.motion = on),
        )
        .heading(tr("Motion"))
        .hint(hint)
        .enabled(!reduced),
    );
    params
}

fn change(cx: &mut App, change: impl FnOnce(&mut LandscapeSettings)) {
    settings::update_landscape(cx, change);
    cx.refresh_windows();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_profile_has_nothing_changed_and_no_scene_hides_the_rest() {
        let ids = |params: &[Param]| -> Vec<String> {
            params.iter().map(|param| param.id.to_string()).collect()
        };
        let fresh = params(LandscapeSettings::default(), false, true);
        assert_eq!(
            ids(&fresh),
            ["landscape.scene", "landscape.time", "landscape.motion"]
        );
        assert!(fresh.iter().all(|param| param.enabled && !param.changed()));
        let still = params(LandscapeSettings::default(), true, true);
        assert!(!still[2].enabled);
        let off = params(
            LandscapeSettings {
                scene: LandscapeScene::Off,
                ..LandscapeSettings::default()
            },
            false,
            true,
        );
        assert_eq!(ids(&off), ["landscape.scene"]);
        assert!(off[0].changed());
    }

    #[test]
    fn every_scene_and_time_has_a_card() {
        for scene in SCENES {
            assert_eq!(LandscapeScene::from_key(scene.key()), Some(scene));
        }
        for (time, _) in TIMES {
            assert_eq!(LandscapeTime::from_key(time.key()), Some(time));
        }
    }
}

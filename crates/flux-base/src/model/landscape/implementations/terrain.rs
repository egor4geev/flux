//! The generator: ridges by midpoint displacement between the control heights, pines along them,
//! snow and rock, glints on the water.

use std::fmt::Write as _;

use crate::model::landscape::implementations::scene_colors::scene_index;
use crate::model::landscape::{
    DetailInk, HORIZON, RANGES, Ridge, RidgeDetail, SceneRandom, Terrain, VIEW_WIDTH,
};
use crate::settings::LandscapeScene;

/// How many times the gap between two control heights is halved.
const HALVINGS: u32 = 5;
/// Fuji's top, and where its slopes begin.
const FUJI_TOP: f32 = 1176.;
const FUJI_FROM: f32 = 805.;
/// Pines stand above the water by this height, and are cut down on the last points before it.
const SHORE: f32 = HORIZON - 1.;

/// The halves of a pine from the tip down: `(offset, depth)` in shares of its width and height.
const PINE: [(f32, f32); 18] = [
    (0.33, 0.36),
    (0.14, 0.32),
    (0.56, 0.54),
    (0.28, 0.49),
    (0.77, 0.73),
    (0.42, 0.65),
    (1., 0.93),
    (0.44, 0.88),
    (0.65, 1.1),
    (-0.65, 1.1),
    (-0.45, 0.87),
    (-1., 0.92),
    (-0.41, 0.63),
    (-0.75, 0.71),
    (-0.31, 0.48),
    (-0.53, 0.54),
    (-0.15, 0.3),
    (-0.34, 0.36),
];

impl Terrain {
    /// The terrain of `scene`; `wooded` — with pines on every ridge and water, whatever the place.
    pub fn new(scene: LandscapeScene, wooded: bool) -> Self {
        let place = scene_index(scene);
        let mut random = SceneRandom::new(79 + place as u64 * 743);
        let water = wooded || matches!(scene, LandscapeScene::Fjords | LandscapeScene::Fuji);
        let ridges = RANGES[place]
            .iter()
            .enumerate()
            .map(|(index, controls)| ridge(scene, index, controls, (wooded, water), &mut random))
            .collect();
        let glints = (0..if water { 78 } else { 0 })
            .map(|_| {
                (
                    round(random.next() * VIEW_WIDTH),
                    round(HORIZON + random.next() * 86.),
                    round(8. + random.next() * 78.),
                    random.next() + 0.5,
                )
            })
            .collect();
        Self { ridges, glints }
    }
}

fn ridge(
    scene: LandscapeScene,
    index: usize,
    controls: &[f32],
    (wooded, water): (bool, bool),
    random: &mut SceneRandom,
) -> Ridge {
    let forest = scene == LandscapeScene::Forest;
    let roughness = match (scene, index) {
        (LandscapeScene::Forest, _) => 10.,
        (LandscapeScene::Fuji, 1) => 4.,
        (_, 0 | 1) => 24.,
        _ => 12.,
    };
    let mut heights = displaced(controls, roughness, random);
    if scene == LandscapeScene::Fuji && index == 1 {
        raise_fuji(&mut heights, random);
    }
    let has_pines = ((forest || wooded) && index >= 1)
        || (index == 4 && !matches!(scene, LandscapeScene::Alps | LandscapeScene::Kamchatka));
    let pines = if has_pines {
        pines(&heights, index, forest, water, random)
    } else {
        String::new()
    };
    let details = match (scene, index) {
        (LandscapeScene::Fuji, 1) => snow_cones(&[(FUJI_TOP, 54., 230.)], random),
        (LandscapeScene::Kamchatka, 1) => snow_cones(
            &[(310., 48., 150.), (1120., 91., 105.), (1600., 55., 150.)],
            random,
        ),
        (LandscapeScene::Alps, 0 | 1) => snowy_tops(controls),
        _ => Vec::new(),
    };
    Ridge {
        heights,
        pines,
        details,
    }
}

/// The control heights with the gaps between them filled in.
fn displaced(controls: &[f32], roughness: f32, random: &mut SceneRandom) -> Vec<f32> {
    fn divide(
        (from, to): (f32, f32),
        halvings: u32,
        roughness: f32,
        random: &mut SceneRandom,
        out: &mut Vec<f32>,
    ) {
        if halvings == 0 {
            out.push(from);
            return;
        }
        let middle = (from + to) * 0.5 + (random.next() - 0.5) * roughness;
        divide((from, middle), halvings - 1, roughness * 0.55, random, out);
        divide((middle, to), halvings - 1, roughness * 0.55, random, out);
    }
    let mut out = Vec::with_capacity((controls.len() - 1) * (1 << HALVINGS) + 1);
    for pair in controls.windows(2) {
        divide((pair[0], pair[1]), HALVINGS, roughness, random, &mut out);
    }
    out.extend(controls.last());
    out
}

/// The even slopes of the volcano in place of the ridge.
fn raise_fuji(heights: &mut [f32], random: &mut SceneRandom) {
    let step = VIEW_WIDTH / (heights.len() - 1) as f32;
    for (index, height) in heights.iter_mut().enumerate() {
        let x = index as f32 * step;
        if x > FUJI_FROM {
            let away = (x - FUJI_TOP).abs();
            *height = 54.
                + (away - 23.).max(0.) * 0.69 / (1. + away * 0.00185)
                + (random.next() - 0.5) * 2.;
        }
    }
}

/// The pines along a ridge: taller to the edges of the picture, so the middle stays calm.
fn pines(
    heights: &[f32],
    index: usize,
    forest: bool,
    water: bool,
    random: &mut SceneRandom,
) -> String {
    let tallest = [0., 12., 23., 37., 75.][index] * if forest { 1. } else { 0.58 };
    let mut path = String::new();
    let mut x = 0.;
    while x <= VIEW_WIDTH {
        let at = round(x * (heights.len() - 1) as f32 / VIEW_WIDTH) as usize;
        let y = round(heights[at]);
        if !(water && y >= SHORE) {
            let height = (0.38 + random.next() * 0.8) * tallest * (0.16 + (x - 800.).abs() / 990.);
            let near_water = if water {
                ((SHORE - y) / 23.).min(1.)
            } else {
                1.
            };
            pine(&mut path, x, y, round(height * near_water));
        }
        x += 3. + (random.next() * 5.).floor();
    }
    path
}

fn pine(path: &mut String, x: f32, y: f32, height: f32) {
    let tip = round(y - height);
    let width = (height * 0.17).max(1.3);
    write!(path, "M{x} {tip}").ok();
    for (offset, depth) in PINE {
        let (x, y) = (round(x + width * offset), round(tip + height * depth));
        write!(path, "L{x} {y}").ok();
    }
    path.push('Z');
}

/// The snow of volcanoes (`(x, top, half of the width)`) and the rock between its tongues.
fn snow_cones(cones: &[(f32, f32, f32)], random: &mut SceneRandom) -> Vec<RidgeDetail> {
    let mut details = Vec::new();
    for &(x, top, half) in cones {
        let mut path = format!("M{} {}", x - half, top + 72.);
        for step in -16..=16_i32 {
            let tongue = if step % 3 == 0 { 10. } else { 0. };
            let at = round(x + step as f32 * half / 16.);
            let edge = round(top + 46. + step.abs() as f32 * 1.3 + random.next() * 22. + tongue);
            write!(path, "L{at} {edge}").ok();
        }
        write!(path, "v-135h-{}Z", half * 2.).ok();
        details.push(RidgeDetail {
            path,
            ink: DetailInk::Snow,
            opacity: 0.91,
        });
        for index in 0..12 {
            let side = if index % 2 == 1 { -1. } else { 1. };
            let away = round(random.next() * half * 0.94);
            let down = 68. + round(random.next() * 76.);
            details.push(RidgeDetail {
                path: format!(
                    "M{} {}l{} {down}l{} -5Z",
                    x + side * 9.,
                    top + 21.,
                    side * away,
                    -side * 20.
                ),
                ink: DetailInk::Rock,
                opacity: 0.14,
            });
        }
    }
    details
}

/// The lit slopes of the high tops among the control heights.
fn snowy_tops(controls: &[f32]) -> Vec<RidgeDetail> {
    let step = VIEW_WIDTH / (controls.len() - 1) as f32;
    (2..controls.len() - 1)
        .filter(|&i| {
            controls[i] < controls[i - 1] && controls[i] <= controls[i + 1] && controls[i] <= 125.
        })
        .map(|i| RidgeDetail {
            path: format!(
                "M{} {}l-74 50 43 -14 -29 25 61 -39 -12 3 19 -12 16 11Z",
                i as f32 * step,
                controls[i] - 2.
            ),
            ink: DetailInk::Snow,
            opacity: 0.47,
        })
        .collect()
}

/// To the nearest whole number, halves up.
fn round(value: f32) -> f32 {
    (value + 0.5).floor()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACES: [LandscapeScene; 5] = [
        LandscapeScene::Alps,
        LandscapeScene::Fjords,
        LandscapeScene::Forest,
        LandscapeScene::Fuji,
        LandscapeScene::Kamchatka,
    ];

    #[test]
    fn a_place_is_always_the_same_mountains() {
        for scene in PLACES {
            assert_eq!(Terrain::new(scene, false), Terrain::new(scene, false));
        }
        assert_ne!(
            Terrain::new(LandscapeScene::Alps, false),
            Terrain::new(LandscapeScene::Kamchatka, false)
        );
    }

    #[test]
    fn every_ridge_runs_through_its_control_heights() {
        for (place, scene) in PLACES.into_iter().enumerate() {
            let terrain = Terrain::new(scene, false);
            assert_eq!(terrain.ridges.len(), 5);
            for (index, ridge) in terrain.ridges.iter().enumerate() {
                assert_eq!(ridge.heights.len(), 20 * 32 + 1);
                if scene == LandscapeScene::Fuji && index == 1 {
                    continue;
                }
                for (at, control) in RANGES[place][index].iter().enumerate() {
                    assert_eq!(ridge.heights[at * 32], *control);
                }
            }
        }
    }

    #[test]
    fn pines_and_water_stand_where_they_belong() {
        let pines = |scene, wooded| -> Vec<bool> {
            Terrain::new(scene, wooded)
                .ridges
                .iter()
                .map(|ridge| !ridge.pines.is_empty())
                .collect()
        };
        assert_eq!(pines(LandscapeScene::Alps, false), [false; 5]);
        assert_eq!(
            pines(LandscapeScene::Forest, false),
            [false, true, true, true, true]
        );
        assert_eq!(
            pines(LandscapeScene::Fjords, false),
            [false, false, false, false, true]
        );
        assert_eq!(
            pines(LandscapeScene::Alps, true),
            [false, true, true, true, true]
        );
        assert_eq!(Terrain::new(LandscapeScene::Fuji, false).glints.len(), 78);
        assert!(
            Terrain::new(LandscapeScene::Forest, false)
                .glints
                .is_empty()
        );
    }
}

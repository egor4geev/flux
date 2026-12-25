use crate::model::landscape::{Composition, DayPeriod, Halo};
use crate::settings::LandscapeScene;
use crate::ui::landscape::Surface;

const PANORAMA: Composition = Composition {
    fade: &[(0., 1.), (0.42, 1.), (0.63, 0.8), (0.93, 0.)],
    halo: Some(Halo {
        center: (0.5, 0.52),
        radius: (0.32, 0.56),
        from: 0.06,
        to: 0.97,
    }),
    opacity: 1.,
    wooded: false,
};

impl Surface {
    /// How the mountains stand on this screen in `scene` at `period`.
    pub(in crate::ui::landscape) fn composition(
        self,
        scene: LandscapeScene,
        period: DayPeriod,
    ) -> Composition {
        match self {
            Surface::Start => Composition {
                // The light of a day is the brightest: held back, the text on it stays first.
                opacity: match (period, scene) {
                    (DayPeriod::Day, LandscapeScene::Alps) => 0.68,
                    (DayPeriod::Day, scene) if scene != LandscapeScene::Fuji => 0.82,
                    _ => 1.,
                },
                ..PANORAMA
            },
            Surface::NewChat => Composition {
                fade: &[(0., 0.), (0.28, 0.69), (0.68, 0.8), (1., 0.)],
                halo: Some(Halo {
                    center: (0.5, 0.38),
                    radius: (0.41, 0.52),
                    from: 0.16,
                    to: 1.,
                }),
                opacity: 0.58,
                ..PANORAMA
            },
            Surface::EmptyEditor => Composition {
                fade: &[(0., 0.), (0.45, 0.8), (0.95, 1.)],
                opacity: 0.42,
                ..PANORAMA
            },
            Surface::EmptyList => Composition {
                fade: &[(0.06, 0.), (0.32, 0.13), (0.53, 0.53), (1., 0.73)],
                halo: Some(Halo {
                    center: (0.5, 0.42),
                    radius: (0.53, 0.38),
                    from: 0.,
                    to: 1.,
                }),
                wooded: true,
                ..PANORAMA
            },
            // Fields and answers stand here, not two words: the calm place is larger and denser.
            Surface::Gate => Composition {
                halo: Some(Halo {
                    center: (0.5, 0.47),
                    radius: (0.48, 0.62),
                    from: 0.34,
                    to: 1.,
                }),
                ..Surface::EmptyList.composition(scene, period)
            },
            Surface::About => Composition {
                fade: &[(0., 0.), (0.24, 1.), (0.62, 1.), (1., 0.)],
                ..PANORAMA
            },
            Surface::WhatsNew | Surface::FirstRun => Composition {
                fade: &[(0., 1.), (0.55, 1.), (1., 0.)],
                halo: None,
                ..PANORAMA
            },
            Surface::Card | Surface::Sample => Composition {
                fade: &[(0., 1.), (1., 1.)],
                halo: None,
                ..PANORAMA
            },
        }
    }

    /// Birds fly over a panorama; over a quiet background they would be a distraction.
    pub(in crate::ui::landscape) fn has_birds(self) -> bool {
        matches!(
            self,
            Surface::Start | Surface::FirstRun | Surface::About | Surface::Sample
        )
    }

    /// The height of the start page's panorama in a window this large.
    pub(in crate::ui::landscape) fn panorama_height(window: (f32, f32)) -> f32 {
        let (width, height) = window;
        if width <= 650. {
            243.
        } else if height <= 650. {
            256.
        } else if height <= 780. {
            height * 0.34
        } else {
            (height * 0.42).clamp(255., 600.)
        }
    }
}

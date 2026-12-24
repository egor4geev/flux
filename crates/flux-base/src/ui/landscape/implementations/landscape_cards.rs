use std::sync::Arc;

use gpui::prelude::*;
use gpui::{App, Context, Corners, Entity, RenderImage, Rgba, Window, canvas, px};

use crate::api::Appearance;
use crate::model::landscape::{DayPeriod, PictureSpec};
use crate::settings::{LandscapeScene, LandscapeTime};
use crate::theme::Theme;
use crate::ui::landscape::implementations::landscape_picture::{render, whole_size};
use crate::ui::landscape::{LandscapeCards, Surface};

/// More pictures than a page shows at once: the oldest go (the theme changed, the window was resized).
const MOST: usize = 24;

impl LandscapeCards {
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.on_release(|this, cx| {
            for (_, image) in this.pictures.drain(..) {
                if let Some(image) = image {
                    cx.drop_image(image, None);
                }
            }
        })
        .detach();
        Self::default()
    }

    /// `scene` at `time` as it looks in `theme`, over the whole parent, with round corners of `radius`.
    /// Until it is prepared, nothing is drawn.
    pub fn picture(
        this: &Entity<Self>,
        scene: LandscapeScene,
        time: LandscapeTime,
        theme: &Theme,
        radius: f32,
    ) -> impl IntoElement + use<> {
        let asked = this.clone();
        let shown = this.clone();
        let period = DayPeriod::now(time);
        let dark = theme.appearance == Appearance::Dark;
        let background = u32::from(Rgba::from(theme.ui.editor)) >> 8;
        canvas(
            move |bounds, window: &mut Window, cx: &mut App| {
                let place = (bounds.size.width.into(), bounds.size.height.into());
                let (size, scale) = whole_size(place, window.scale_factor());
                let spec = PictureSpec {
                    scene,
                    period,
                    dark,
                    background,
                    size,
                    scale,
                    composition: Surface::Card.composition(scene, period),
                };
                asked.update(cx, |cards, cx| cards.want(spec, cx));
                spec
            },
            move |bounds, spec, window, cx| {
                if let Some(image) = shown.read(cx).ready(&spec) {
                    window
                        .paint_image(bounds, Corners::all(px(radius)), image, 0, false)
                        .ok();
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }

    fn ready(&self, spec: &PictureSpec) -> Option<Arc<RenderImage>> {
        let (_, image) = self.pictures.iter().find(|(known, _)| known == spec)?;
        image.clone()
    }

    fn want(&mut self, spec: PictureSpec, cx: &mut Context<Self>) {
        if self.pictures.iter().any(|(known, _)| *known == spec) {
            return;
        }
        if self.pictures.len() >= MOST
            && let (_, Some(old)) = self.pictures.remove(0)
        {
            cx.drop_image(old, None);
        }
        self.pictures.push((spec, None));
        let picture = render(spec, cx);
        cx.spawn(async move |this, cx| {
            let picture = picture.await;
            this.update(cx, |this, cx| {
                let slot = this.pictures.iter_mut().find(|(known, _)| *known == spec);
                match (slot, picture) {
                    (Some((_, slot)), picture) => *slot = picture,
                    (None, Some(late)) => cx.drop_image(late, None),
                    (None, None) => {}
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{App, AppContext as _, Context, Image, ImageFormat, RenderImage};

use crate::model::landscape::{DayPeriod, PictureSpec, picture_svg};
use crate::settings;
use crate::ui::landscape::{Flock, LandscapePicture};

/// How often the clock is looked at: after a sleep or a flight to another time zone the light is
/// right within a minute.
const CLOCK: Duration = Duration::from_secs(60);

/// A picture is prepared for a step of widths and heights, not for every pixel of a window being
/// resized.
const WIDTH_STEP: f32 = 160.;
const HEIGHT_STEP: f32 = 32.;
const WHOLE_STEP: f32 = 4.;

/// The most pixels in a picture (8 MB): on a large screen the mountains get a little softer rather
/// than heavier.
const MOST_PIXELS: f32 = 2_000_000.;

/// The size to prepare a picture in for a place of `size`, and its pixels in a point.
pub(in crate::ui::landscape) fn picture_size(size: (f32, f32), scale: f32) -> ((f32, f32), f32) {
    let step = |value: f32, step: f32| (value / step).ceil().max(1.) * step;
    let (width, height) = (step(size.0, WIDTH_STEP), step(size.1, HEIGHT_STEP));
    let scale = scale.min((MOST_PIXELS / (width * height)).sqrt());
    ((width, height), scale)
}

/// The same for a picture shown whole, never cut: its own size, but not for every pixel.
pub(in crate::ui::landscape) fn whole_size(size: (f32, f32), scale: f32) -> ((f32, f32), f32) {
    let step = |value: f32| (value / WHOLE_STEP).ceil().max(1.) * WHOLE_STEP;
    let (width, height) = (step(size.0), step(size.1));
    (
        (width, height),
        scale.min((MOST_PIXELS / (width * height)).sqrt()),
    )
}

impl LandscapePicture {
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.on_release(|this, cx| {
            if let Some((_, image)) = this.shown.take() {
                cx.drop_image(image, None);
            }
        })
        .detach();
        let clock = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(CLOCK).await;
                let looked = this.update(cx, |this, cx| {
                    if DayPeriod::now(settings::landscape(cx).time) != this.period {
                        cx.notify();
                    }
                });
                if looked.is_err() {
                    return;
                }
            }
        });
        Self {
            shown: None,
            shown_at: None,
            wanted: None,
            preparing: None,
            period: DayPeriod::now(settings::landscape(cx).time),
            flock: cx.new(|_| Flock::new()),
            _clock: clock,
        }
    }

    /// The frame being drawn needs this picture: if it is another one, it is prepared.
    pub fn want(&mut self, spec: PictureSpec, cx: &mut Context<Self>) {
        self.wanted = Some(spec);
        if self.preparing.is_none() && !self.shows(&spec) {
            self.prepare(spec, cx);
        }
    }

    fn shows(&self, spec: &PictureSpec) -> bool {
        self.shown.as_ref().is_some_and(|(shown, _)| shown == spec)
    }

    fn prepare(&mut self, spec: PictureSpec, cx: &mut Context<Self>) {
        let picture = render(spec, cx);
        self.preparing = Some(cx.spawn(async move |this, cx| {
            let picture = picture.await;
            this.update(cx, |this, cx| {
                this.preparing = None;
                let Some(image) = picture else { return };
                this.shown_at.get_or_insert_with(Instant::now);
                if let Some((_, old)) = this.shown.replace((spec, image)) {
                    cx.drop_image(old, None);
                }
                if let Some(wanted) = this.wanted.filter(|wanted| *wanted != spec) {
                    this.prepare(wanted, cx);
                }
                cx.notify();
            })
            .ok();
        }));
    }
}

/// Draws the picture off the main thread.
pub(in crate::ui::landscape) fn render(
    spec: PictureSpec,
    cx: &App,
) -> gpui::Task<Option<Arc<RenderImage>>> {
    let renderer = cx.svg_renderer();
    cx.background_spawn(async move {
        Image::from_bytes(ImageFormat::Svg, picture_svg(&spec).into_bytes())
            .to_image_data(renderer)
            .inspect_err(|error| log::error!("landscape: {error:#}"))
            .ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_serves_a_step_of_sizes() {
        let (size, scale) = picture_size((1240., 344.), 2.);
        assert_eq!((size, scale), ((1280., 352.), 2.));
        assert_eq!(picture_size((1130., 330.), 2.).0, size);
        assert_ne!(picture_size((1281., 344.), 2.).0, size);
        // Never empty, even before the first layout.
        assert_eq!(picture_size((0., 0.), 1.).0, (160., 32.));
        // A picture shown whole is as large as its place, to a few points.
        assert_eq!(whole_size((237.4, 88.), 2.), ((240., 88.), 2.));
        assert_eq!(whole_size((0., 0.), 1.).0, (4., 4.));
    }

    #[test]
    fn a_large_screen_gets_a_picture_of_a_bounded_size() {
        let ((width, height), scale) = picture_size((3440., 600.), 2.);
        assert!(width * scale * height * scale <= MOST_PIXELS * 1.001);
        assert!(scale > 0.9);
    }
}

use std::time::Duration;

use gpui::{AnimationExt, AnyElement, ElementId, IntoElement, Pixels, Styled, px};

use crate::base::model::motion::{
    BOUNCE, Curve, DIALOG_SCALE, FADE, POP, POP_SCALE, enabled, lerp,
};
use crate::base::services::motion::slow_motion;
use crate::base::ui::motion::{Appear, FromPoint, Look};

impl Appear {
    /// A popover or a menu: grows out of its anchor (`origin`, e.g. `(0., 0.)` under a click at its
    /// top left corner).
    pub fn pop(origin: (f32, f32)) -> Self {
        Self {
            curve: POP,
            delay: Duration::ZERO,
            scale: POP_SCALE,
            origin,
            offset: (0., 0.),
            fade: 0.45,
        }
    }

    /// A dialog or a picker under the title bar: grows a little from its top middle, dropping in
    /// by a few pixels.
    pub fn dialog() -> Self {
        Self {
            curve: POP,
            delay: Duration::ZERO,
            scale: DIALOG_SCALE,
            origin: (0.5, 0.),
            offset: (0., -8.),
            fade: 0.45,
        }
    }

    /// Slides in from an offset (`(SLIDE, 0.)` — from the right) as it fades in.
    pub fn slide(dx: f32, dy: f32) -> Self {
        Self {
            curve: BOUNCE,
            delay: Duration::ZERO,
            scale: 1.,
            origin: (0.5, 0.5),
            offset: (dx, dy),
            fade: 0.4,
        }
    }

    /// Only fades in.
    pub fn fade() -> Self {
        Self {
            curve: FADE,
            delay: Duration::ZERO,
            scale: 1.,
            origin: (0.5, 0.5),
            offset: (0., 0.),
            fade: 1.,
        }
    }

    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }

    /// Starts after `delay` — for a staggered list (`motion::stagger`).
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    pub fn origin(mut self, x: f32, y: f32) -> Self {
        self.origin = (x, y);
        self
    }

    /// The look of the element at `value` (the curve's value, 0 → 1).
    pub fn style<E: Styled>(&self, element: E, value: f32) -> E {
        let opacity = (value / self.fade.max(0.01)).clamp(0., 1.);
        let mut element = element.opacity(opacity);
        if self.scale != 1. {
            element = element
                .transform_scale(lerp(self.scale, 1., value))
                .transform_origin(self.origin.0, self.origin.1);
        }
        if self.offset != (0., 0.) {
            let rest = 1. - value;
            element =
                element.transform_translate(px(self.offset.0 * rest), px(self.offset.1 * rest));
        }
        element
    }

    /// `element`, appearing.
    pub fn apply<E>(self, id: impl Into<ElementId>, element: E) -> AnyElement
    where
        E: Styled + IntoElement + 'static,
    {
        if !enabled() {
            return element.into_any_element();
        }
        let duration = self.curve.duration();
        let delay = self.delay.mul_f32(slow_motion());
        let total = delay + duration;
        let (delay, length) = (delay.as_secs_f32(), duration.as_secs_f32());
        element
            .with_animation(id, gpui::Animation::new(total), move |element, t| {
                let elapsed = t * (delay + length) - delay;
                let value = if t >= 1. {
                    1.
                } else if elapsed <= 0. {
                    0.
                } else {
                    self.curve.ease(elapsed / length)
                };
                self.style(element, value)
            })
            .into_any_element()
    }
}

// --- overlays ---

impl Appear {
    /// [`Appear::apply`] growing out of a window point instead of a fraction of the element's size:
    /// a context menu out of its click, a popover out of the symbol or the line it is about.
    /// Wherever the window's edges shifted or flipped the element, it grows out of that point. Put
    /// it inside the `anchored`: a `deferred` element paints later, outside whatever is around it.
    pub fn apply_from<E>(
        self,
        id: impl Into<ElementId>,
        anchor: gpui::Point<Pixels>,
        element: E,
    ) -> AnyElement
    where
        E: Styled + IntoElement + 'static,
    {
        if !enabled() {
            return element.into_any_element();
        }
        FromPoint {
            id: Some(id.into()),
            anchor,
            element: Some(element),
            look: Look::Appear(self),
        }
        .into_any_element()
    }
}

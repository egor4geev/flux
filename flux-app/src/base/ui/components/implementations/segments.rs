use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, Bounds, IntoElement, canvas, div, px};

use crate::base::motion::{self, TransitionExt};
use crate::base::theme::UiColors;
use crate::base::ui::components::{RADIUS_SM, Segments};

impl Segments {
    /// The control's first child: measures where it is, before its segments.
    pub fn measure_origin(self: &Rc<Self>) -> impl IntoElement {
        let segments = self.clone();
        canvas(
            move |bounds, _, _| segments.origin.set(bounds.origin),
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// A child of each segment: measures its place, for the pill.
    pub fn measure(self: &Rc<Self>, index: usize) -> impl IntoElement {
        let segments = self.clone();
        canvas(
            move |bounds, window, _| {
                let place = Bounds {
                    origin: bounds.origin - segments.origin.get(),
                    size: bounds.size,
                };
                let mut places = segments.places.borrow_mut();
                if places.len() <= index {
                    places.resize(index + 1, None);
                }
                if places[index] != Some(place) {
                    places[index] = Some(place);
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        // Insets of its own: without them it would sit where the segment's content starts.
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// The pill under the selected segment, once its place is known: it glides to the next one
    /// chosen ([`motion::POP`]).
    pub fn pill(
        &self,
        selected: Option<usize>,
        id: &'static str,
        ui: UiColors,
    ) -> Option<AnyElement> {
        let place = (*self.places.borrow()).get(selected?).copied().flatten()?;
        let target = [
            f32::from(place.origin.x),
            f32::from(place.origin.y),
            f32::from(place.size.width),
            f32::from(place.size.height),
        ];
        Some(
            div()
                .absolute()
                .rounded(px(RADIUS_SM))
                .bg(ui.list_selected)
                .with_transition(id, target, motion::POP, |pill, [x, y, width, height]| {
                    pill.left(px(x)).top(px(y)).w(px(width)).h(px(height))
                })
                .into_any_element(),
        )
    }
}

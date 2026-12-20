use std::panic::Location;
use std::time::Instant;

use gpui::{
    AnyElement, App, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Styled, Window,
};

use crate::base::model::motion::{EXIT_SCALE, lerp};
use crate::base::services::motion::slow_motion;
use crate::base::ui::motion::{Appear, FromPoint, Look};

impl<E: Styled + IntoElement + 'static> IntoElement for FromPoint<E> {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl<E: Styled + IntoElement + 'static> Element for FromPoint<E> {
    /// The element, and its scale.
    type RequestLayoutState = (AnyElement, f32);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        self.id.clone()
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let element = self.element.take().expect("laid out once");
        let (element, scale) = match self.look {
            Look::Leaving(progress) => (
                element.opacity(1. - progress),
                lerp(1., EXIT_SCALE, progress),
            ),
            Look::Appear(appear) => {
                // When it was first drawn: the state lives while the element is drawn each frame.
                let since = match global_id {
                    Some(global_id) => {
                        window.with_element_state(global_id, |since: Option<Instant>, _| {
                            let since = since.unwrap_or_else(Instant::now);
                            (since, since)
                        })
                    }
                    None => Instant::now(),
                };
                let delay = appear.delay.mul_f32(slow_motion());
                let (value, done) = match since.elapsed().checked_sub(delay) {
                    Some(elapsed) => appear.curve.at(elapsed),
                    None => (0., false),
                };
                if !done {
                    window.request_animation_frame();
                }
                // The fade and the offset as `Appear::style` has them; the scale is painted here.
                let look = Appear {
                    scale: 1.,
                    ..appear
                };
                (look.style(element, value), lerp(appear.scale, 1., value))
            }
        };
        let mut element = element.into_any_element();
        let layout_id = element.request_layout(window, cx);
        (layout_id, (element, scale))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: gpui::Bounds<Pixels>,
        (element, _): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        element.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: gpui::Bounds<Pixels>,
        (element, scale): &mut Self::RequestLayoutState,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_element_scale(Some(*scale), self.anchor, |window| {
            element.paint(window, cx)
        });
    }
}

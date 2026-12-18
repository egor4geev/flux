use std::panic::Location;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId,
    Pixels, Window, point, px,
};

use crate::base::motion;
use crate::base::ui::notifications::{Glide, GlideState};

/// A card glides to its new place in the stack only when it has moved by more than this (layout
/// rounding is not a move).
const GLIDE_MIN: f32 = 0.5;

impl Glide {
    pub(in crate::base::ui::notifications) fn new(
        id: impl Into<ElementId>,
        child: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            child: Some(child.into_any_element()),
        }
    }
}

impl IntoElement for Glide {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Glide {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let mut child = self.child.take().expect("laid out once");
        let layout_id = child.request_layout(window, cx);
        (layout_id, child)
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        let rise = window.viewport_size().height - bounds.bottom();
        let shift = window.with_element_state(
            global_id.expect("a glide has an id"),
            |state: Option<GlideState>, window| {
                let mut state = state.unwrap_or(GlideState {
                    rise,
                    from: 0.,
                    since: Instant::now(),
                });
                let moved = f32::from(rise - state.rise);
                if moved.abs() > GLIDE_MIN {
                    // Raised by `moved`: drawn that much lower at first, where it was.
                    let (current, _) = state.shift();
                    state.from = if motion::enabled() {
                        current + moved
                    } else {
                        0.
                    };
                    state.since = Instant::now();
                    state.rise = rise;
                }
                let (shift, done) = state.shift();
                if done {
                    state.from = 0.;
                } else {
                    window.request_animation_frame();
                }
                (shift, state)
            },
        );
        window.with_element_offset(point(px(0.), px(shift)), |window| {
            child.prepaint(window, cx)
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
    }
}

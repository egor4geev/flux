use std::panic::Location;

use gpui::{
    AnyElement, App, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window, px,
};

use crate::base::model::motion::{HeightGlide, enabled};
use crate::base::ui::motion::GlideHeight;

// --- A height that glides ---

/// A box whose height glides ([`SMOOTH`](crate::base::model::motion::SMOOTH)) to its content's whenever that changes: a dialog whose
/// rows come and go (a validation error, "Loading…") grows and shrinks instead of snapping — let
/// the rows that come fade in ([`Appear::fade`](crate::base::ui::motion::structs::appear::Appear::fade)). The content keeps its natural height and is
/// measured as it is drawn; the box follows from the next frame, clipping the content to its
/// height — wrap the rows that come and go, not a field whose focus ring draws outside it. As wide
/// as its parent lays it out. Off: the box is simply as tall as its content.
pub fn glide_height(id: impl Into<ElementId>, content: impl IntoElement) -> GlideHeight {
    GlideHeight {
        id: id.into(),
        content: Some(content.into_any_element()),
    }
}

impl IntoElement for GlideHeight {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for GlideHeight {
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
        global_id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        use gpui::{ParentElement as _, Styled as _};
        let glide = window.with_element_state(
            global_id.expect("a glide has an id"),
            |state: Option<std::rc::Rc<std::cell::RefCell<HeightGlide>>>, _| {
                let state = state.unwrap_or_default();
                (state.clone(), state)
            },
        );
        let (height, running) = if enabled() {
            glide.borrow().current()
        } else {
            (None, false)
        };
        if running {
            window.request_animation_frame();
        }
        let measure = gpui::canvas(
            move |bounds, window, _| {
                if glide.borrow_mut().measured(f32::from(bounds.size.height)) {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let content = gpui::div()
            .flex_none()
            .relative()
            .children(self.content.take())
            .child(measure);
        let mut element = gpui::div().flex().flex_col();
        if let Some(height) = height {
            element = element.h(px(height)).overflow_hidden();
        }
        let mut element = element.child(content).into_any_element();
        let layout_id = element.request_layout(window, cx);
        (layout_id, element)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: gpui::Bounds<Pixels>,
        element: &mut AnyElement,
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
        element: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}

use std::panic::Location;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window, point, px,
};

use crate::base::ui::tab_strip::Slot;

impl IntoElement for Slot {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Slot {
    type RequestLayoutState = AnyElement;
    /// How far the tab is drawn from its place.
    type PrepaintState = f32;

    fn id(&self) -> Option<ElementId> {
        None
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
        let mut element = self.element.take().expect("laid out once");
        let layout_id = element.request_layout(window, cx);
        (layout_id, element)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        element: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> f32 {
        let offset = self
            .state
            .borrow_mut()
            .measured(self.id, bounds, &self.scroll);
        if offset != 0. {
            window.request_animation_frame();
        }
        element.prepaint(window, cx);
        offset
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        element: &mut AnyElement,
        offset: &mut f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        let translate = point(px(*offset), px(0.));
        window.with_element_transform(None, bounds.origin, Some(translate), |window| {
            element.paint(window, cx)
        });
    }
}

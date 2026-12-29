use std::panic::Location;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};

use crate::ui::gallery::structs::board_gallery::BoardGallery;
use crate::ui::gallery::structs::moving_card::MovingCard;

impl BoardGallery {
    pub(in crate::ui::gallery) fn moving_card(
        &self,
        element: impl IntoElement,
        index: usize,
        thumb_height: Option<Pixels>,
        viewer: bool,
    ) -> MovingCard {
        MovingCard {
            element: Some(element.into_any_element()),
            motion: self.motion.clone(),
            index,
            thumb_height,
            viewer,
        }
    }
}

impl IntoElement for MovingCard {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for MovingCard {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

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
        (element.request_layout(window, cx), element)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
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
        mut bounds: Bounds<Pixels>,
        element: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(height) = self.thumb_height {
            bounds.size.height = height;
        }
        let target = self
            .motion
            .borrow_mut()
            .place(self.index, bounds, self.viewer);
        if bounds == target || bounds.size.width <= gpui::px(0.) {
            return element.paint(window, cx);
        }
        let scale = target.size.width / bounds.size.width;
        window.with_element_transform(
            Some(scale),
            bounds.center(),
            Some(target.center() - bounds.center()),
            |window| element.paint(window, cx),
        );
    }
}

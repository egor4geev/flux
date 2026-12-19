use std::panic::Location;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId,
    Pixels, Window, div,
};

use crate::base::motion::{self, Leaving};
use crate::base::ui::context_menu::{ContextMenu, MenuSlot, SlotState, place};

impl IntoElement for MenuSlot {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for MenuSlot {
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
        let open = self.open.take();
        let leaving = window.with_element_state(
            global_id.expect("a menu slot has an id"),
            |state: Option<SlotState>, window| {
                let mut state = state.unwrap_or_default();
                let gone = state
                    .shown
                    .as_ref()
                    .is_some_and(|(shown, _)| open.as_ref().is_none_or(|(menu, _)| menu != shown));
                if gone {
                    let shown = state.shown.take();
                    state.leaving = shown.filter(|_| motion::enabled()).map(Leaving::new);
                }
                if state.leaving.as_ref().is_some_and(Leaving::done) {
                    state.leaving = None;
                }
                state.shown = open.clone();
                let leaving = state.leaving.as_ref().map(|leaving| {
                    let (menu, position) = leaving.value.clone();
                    (menu, position, leaving.progress(window))
                });
                (leaving, state)
            },
        );
        let leaving = leaving.map(|(menu, position, progress)| {
            let view = motion::leaving_from(div().child(menu), progress, position);
            place(position, motion::inert(view))
        });
        let open = open.map(|(menu, position)| ContextMenu::overlay(&menu, position));
        // Out of the owner's flow: the menus are drawn over the window anyway.
        let mut element = div()
            .absolute()
            .children(leaving)
            .children(open)
            .into_any_element();
        let layout_id = element.request_layout(window, cx);
        (layout_id, element)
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
        _: Bounds<Pixels>,
        element: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}

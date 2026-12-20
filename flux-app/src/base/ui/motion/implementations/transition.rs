use std::panic::Location;
use std::time::Instant;

use gpui::{
    AnyElement, App, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Styled, Window,
};

use crate::base::model::motion::{Animatable, TransitionState};
use crate::base::ui::motion::Transition;

impl<E: IntoElement + 'static, T: Animatable> IntoElement for Transition<E, T> {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl<E: IntoElement + 'static, T: Animatable> Element for Transition<E, T> {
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
        let (target, initial, curve) = (self.target, self.initial, self.curve);
        let value = window.with_element_state(
            global_id.expect("a transition has an id"),
            |state: Option<TransitionState<T>>, window| {
                let mut state = state.unwrap_or_else(|| TransitionState {
                    from: initial.unwrap_or(target),
                    to: target,
                    since: Instant::now(),
                });
                if state.to != target {
                    let (current, _) = state.value(curve);
                    state.from = current;
                    state.to = target;
                    state.since = Instant::now();
                }
                let (value, done) = state.value(curve);
                if !done {
                    window.request_animation_frame();
                }
                (value, state)
            },
        );
        let element = self.element.take().expect("laid out once");
        let mut element = (self.animator)(element, value).into_any_element();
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

/// A transition keeps the element it animates buildable: styles, listeners, a tooltip and children
/// go to that element (`ui::available(..).on_click(..)`), and the animator's styles come last.
impl<E: IntoElement + Styled + 'static, T: Animatable> Styled for Transition<E, T> {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.element
            .as_mut()
            .expect("built before it is laid out")
            .style()
    }
}

impl<E, T> gpui::InteractiveElement for Transition<E, T>
where
    E: IntoElement + gpui::InteractiveElement + 'static,
    T: Animatable,
{
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.element
            .as_mut()
            .expect("built before it is laid out")
            .interactivity()
    }
}

impl<E, T> gpui::StatefulInteractiveElement for Transition<E, T>
where
    E: IntoElement + gpui::StatefulInteractiveElement + 'static,
    T: Animatable,
{
}

impl<E: IntoElement + gpui::ParentElement + 'static, T: Animatable> gpui::ParentElement
    for Transition<E, T>
{
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.element
            .as_mut()
            .expect("built before it is laid out")
            .extend(elements)
    }
}

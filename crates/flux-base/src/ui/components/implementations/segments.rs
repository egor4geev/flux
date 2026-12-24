use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, App, Bounds, Div, IntoElement, Window, canvas, div, px};

use crate::motion::{self, TransitionExt};
use crate::theme::UiColors;
use crate::ui::components::implementations::surfaces::segment_shadow;
use crate::ui::components::{RADIUS_SM, Segments};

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
        self.glide(selected, id, |pill| pill.bg(ui.list_selected))
    }

    /// The same pill as a raised piece of the page: for a control with a backdrop of its own
    /// (Settings).
    pub fn raised_pill(
        &self,
        selected: Option<usize>,
        id: &'static str,
        ui: UiColors,
    ) -> Option<AnyElement> {
        self.glide(selected, id, |pill| {
            pill.bg(ui.editor).shadow(segment_shadow(ui))
        })
    }

    /// The control on its backdrop: `parts` side by side, each `height` tall and as wide as it
    /// needs, with the raised pill under the `chosen` one; a click on another calls `choose` with
    /// its index.
    pub fn control(
        self: &Rc<Self>,
        id: &'static str,
        chosen: usize,
        height: f32,
        parts: impl IntoIterator<Item = AnyElement>,
        choose: impl Fn(usize, &mut Window, &mut App) + 'static,
        ui: UiColors,
    ) -> Div {
        let choose = Rc::new(choose);
        let parts = parts.into_iter().enumerate().map(|(index, part)| {
            let on = index == chosen;
            let choose = choose.clone();
            div()
                .id((id, index))
                .relative()
                .flex_none()
                .h(px(height))
                .px(px(10.))
                .flex()
                .items_center()
                .gap_1p5()
                .rounded(px(RADIUS_SM))
                .whitespace_nowrap()
                .cursor_pointer()
                .text_color(if on { ui.foreground } else { ui.text_muted })
                .when(!on, |part| {
                    part.hover(move |style| style.text_color(ui.foreground))
                })
                .on_click(move |_, window, cx| choose(index, window, cx))
                .child(self.measure(index))
                .child(part)
        });
        div()
            .relative()
            .flex_none()
            .flex()
            .p(px(2.))
            .gap(px(2.))
            .rounded(px(RADIUS_SM + 2.))
            .bg(ui.pressed)
            .child(self.measure_origin())
            .children(self.raised_pill(Some(chosen), id, ui))
            .children(parts)
    }

    fn glide(
        &self,
        selected: Option<usize>,
        id: &'static str,
        look: impl FnOnce(Div) -> Div,
    ) -> Option<AnyElement> {
        let place = (*self.places.borrow()).get(selected?).copied().flatten()?;
        let target = [
            f32::from(place.origin.x),
            f32::from(place.origin.y),
            f32::from(place.size.width),
            f32::from(place.size.height),
        ];
        Some(
            look(div().absolute().rounded(px(RADIUS_SM)))
                .with_transition(id, target, motion::POP, |pill, [x, y, width, height]| {
                    pill.left(px(x)).top(px(y)).w(px(width)).h(px(height))
                })
                .into_any_element(),
        )
    }
}

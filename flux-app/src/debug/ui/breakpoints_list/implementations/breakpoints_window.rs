use gpui::prelude::*;
use gpui::{App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, Window, px};

use crate::base::popup;
use crate::base::theme::Theme;
use crate::debug::api::BreakpointsListEvent;
use crate::debug::{BreakpointsList, BreakpointsWindow};

const WIDTH: f32 = 600.;

const HEIGHT: f32 = 380.;

/// As far from the edges of a narrow window.
const MARGIN: f32 = 24.;

impl EventEmitter<DismissEvent> for BreakpointsWindow {}
impl EventEmitter<BreakpointsListEvent> for BreakpointsWindow {}

impl Focusable for BreakpointsWindow {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.list.focus_handle(cx)
    }
}

impl BreakpointsWindow {
    pub(crate) fn new(list: Entity<BreakpointsList>, cx: &mut Context<Self>) -> Self {
        let events = cx.subscribe(&list, |_, _, event: &BreakpointsListEvent, cx| {
            cx.emit(DismissEvent);
            cx.emit(event.clone());
        });
        Self {
            list,
            _events: events,
        }
    }
}

impl Render for BreakpointsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = window.viewport_size();
        let width = f32::from(view.width) - 2. * MARGIN;
        // A popup stands an eighth of the window down; as much is left below it in a low one.
        let height = f32::from(view.height) * 3. / 4.;
        popup::panel(Theme::ui(cx))
            .w(px(WIDTH.min(width)))
            .h(px(HEIGHT.min(height)))
            .flex()
            .flex_col()
            .child(self.list.clone())
    }
}

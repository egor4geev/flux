use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, KeyDownEvent, Render, Window,
    div, px,
};

use crate::base::components as ui;
use crate::base::theme::Theme;
use crate::i18n::tr;
use crate::project::ui::new_project::NewProjectForm;

const WIDTH: f32 = 880.;

impl EventEmitter<DismissEvent> for NewProjectForm {}

impl Focusable for NewProjectForm {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl NewProjectForm {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
        }
    }
}

impl Render for NewProjectForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        ui::window(ui)
            .id("new-project")
            .track_focus(&self.focus_handle)
            .occlude()
            .w(px(WIDTH))
            .p_6()
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.emit(DismissEvent);
                }
            }))
            .child(div().child(tr("Start a New Project")))
    }
}

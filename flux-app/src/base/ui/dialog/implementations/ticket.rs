use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, PromptResponse, Render, Window,
};

use crate::base::ui::dialog::Ticket;

impl EventEmitter<PromptResponse> for Ticket {}

impl Focusable for Ticket {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.focus
            .clone()
            .unwrap_or_else(|| self.layer.read(cx).focus_handle.clone())
    }
}

impl Render for Ticket {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.layer.clone()
    }
}

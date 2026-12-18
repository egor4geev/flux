use gpui::prelude::*;
use gpui::{Context, Render, Window};

use crate::frame::ui::notifications_panel::DraggedEdge;

impl Render for DraggedEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

use gpui::{Context, IntoElement, Render, Window};

use crate::plugins::ui::view::DraggedEdge;

impl Render for DraggedEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

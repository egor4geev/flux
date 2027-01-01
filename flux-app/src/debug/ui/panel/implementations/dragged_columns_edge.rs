use gpui::{Context, IntoElement, Render, Window};

use crate::debug::ui::panel::DraggedColumnsEdge;

impl Render for DraggedColumnsEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

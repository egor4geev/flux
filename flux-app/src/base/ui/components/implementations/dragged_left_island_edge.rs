use gpui::{Context, IntoElement, Render, Window};

use crate::base::ui::components::DraggedLeftIslandEdge;

impl Render for DraggedLeftIslandEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

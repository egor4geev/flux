use gpui::{Context, IntoElement, Render, Window};

use crate::ui::components::DraggedBottomIslandEdge;

impl Render for DraggedBottomIslandEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

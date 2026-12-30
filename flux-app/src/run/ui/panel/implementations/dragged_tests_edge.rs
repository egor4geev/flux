use gpui::{Context, IntoElement, Render, Window};

use crate::run::ui::panel::DraggedTestsEdge;

impl Render for DraggedTestsEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

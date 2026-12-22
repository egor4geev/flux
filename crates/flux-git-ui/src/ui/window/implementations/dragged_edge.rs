use gpui::prelude::*;
use gpui::{Context, Render, Window};

use crate::ui::window::DraggedEdge;

impl Render for DraggedEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

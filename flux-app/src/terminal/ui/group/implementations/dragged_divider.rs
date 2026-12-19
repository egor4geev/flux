use gpui::prelude::*;
use gpui::{Context, Render, Window};

use crate::terminal::ui::group::DraggedDivider;

impl Render for DraggedDivider {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

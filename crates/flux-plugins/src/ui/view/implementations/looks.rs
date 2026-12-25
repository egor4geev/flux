//! The looks of a view's elements (API 0.12): which part of Flux's own windows an element is drawn
//! as.

use flux_plugin::api::ui::{Style, View};
use gpui::Context;

use crate::ui::view::PluginView;

impl PluginView {
    /// [`Self::set_view`] with the looks of its elements (`ui.set-styled-view`).
    pub fn set_styled_view(&mut self, view: View, styles: Vec<Style>, cx: &mut Context<Self>) {
        self.styles = styles
            .into_iter()
            .map(|style| (style.element as usize, style))
            .collect();
        self.set_elements(view, cx);
    }
}

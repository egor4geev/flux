//! The looks of a view's elements (API 0.12): which part of Flux's own windows an element is drawn
//! as.

use flux_plugin::api::ui::{Look, Style, View};
use gpui::prelude::*;
use gpui::{Context, Div, Hsla, px};

use crate::base::icons::plugin_icon;
use crate::base::theme::UiColors;
use crate::model::view::look_at;
use crate::ui::view::{Chrome, Place, PluginView};

impl PluginView {
    /// [`Self::set_view`] with the looks of its elements (`ui.set-styled-view`).
    pub fn set_styled_view(&mut self, view: View, styles: Vec<Style>, cx: &mut Context<Self>) {
        self.styles = styles
            .into_iter()
            .map(|style| (style.element as usize, style))
            .collect();
        self.watch_shortcuts(cx);
        self.set_elements(view, cx);
    }

    pub(in crate::ui::view) fn look(&self, index: usize) -> Option<Look> {
        look_at(&self.styles, index)
    }

    /// The element belongs to a step of a setup, over the landscape.
    pub(in crate::ui::view) fn in_setup(&self, index: usize) -> bool {
        self.in_setup.get(index).copied().unwrap_or(false)
    }

    /// The width the plugin gave the element.
    pub(in crate::ui::view) fn style_width(&self, index: usize) -> Option<f32> {
        self.styles
            .get(&index)?
            .width
            .map(|width| (width as f32).clamp(MIN_WIDTH, MAX_WIDTH))
    }

    /// The icon the plugin gave the element.
    pub(in crate::ui::view) fn style_icon(
        &self,
        index: usize,
        size: f32,
        color: Hsla,
        ui: UiColors,
    ) -> Option<Div> {
        let name = self.styles.get(&index)?.icon.as_deref()?;
        let icon = plugin_icon(&self.plugin, name, &ui)?;
        Some(icon.render(color).size(px(size)).flex_none())
    }

    /// The element is as tall as its content: in a dialog, a Settings block, on a page that
    /// scrolls.
    pub(in crate::ui::view) fn natural(&self, index: usize) -> bool {
        self.natural_height() || self.on_page.get(index).copied().unwrap_or(false)
    }

    /// Whose distances the window's own strips and content keep.
    pub(in crate::ui::view) fn place(&self) -> Place {
        match self.chrome {
            Chrome::Island | Chrome::Left => Place::Island,
            Chrome::Tab | Chrome::Window => Place::Window,
            Chrome::Dialog => Place::Dialog,
            Chrome::Settings => Place::Settings,
        }
    }
}

/// A width a plugin gives stays within these (the least — a small avatar's).
const MIN_WIDTH: f32 = 16.;

const MAX_WIDTH: f32 = 1200.;

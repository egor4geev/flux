use gpui::prelude::*;
use gpui::{Div, Hsla, SharedString, div, img, px};

use crate::base::model::icons::{ICON_SIZE, IconSource, PluginIcon, source_icon};

impl PluginIcon {
    /// The icon in a box of [`ICON_SIZE`]: in `color`, a file type or brand icon in its own.
    pub fn render(&self, color: Hsla) -> Div {
        match self {
            PluginIcon::Builtin(name) => source_icon(&IconSource::Builtin(*name), color),
            PluginIcon::Brand(path) => div()
                .flex_none()
                .size(px(ICON_SIZE))
                .child(img(path.clone()).size_full()),
            PluginIcon::File(file) => file.render(),
            PluginIcon::Asset(path) => source_icon(&IconSource::Asset(path.clone()), color),
        }
    }

    /// The asset path gpui draws.
    pub fn path(&self) -> SharedString {
        match self {
            PluginIcon::Builtin(name) => name.path().into(),
            PluginIcon::Brand(path) => path.clone(),
            PluginIcon::File(file) => file.source.path(),
            PluginIcon::Asset(path) => path.clone(),
        }
    }
}

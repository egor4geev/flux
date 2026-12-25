use gpui::prelude::*;
use gpui::{Div, FontWeight, div};

use crate::base::icon_themes;
use crate::base::icons::FileIcon;
use crate::base::theme::{Theme, UiColors};

/// A few icons of a set (files, then a folder), drawn as the set draws them, without putting it in
/// use.
pub(crate) fn sample_icons(name: &str, ui: &UiColors) -> Vec<FileIcon> {
    icon_themes::sample_icons(Some(name), ui)
}

/// A line of code by its pieces, each in the color `theme` has for its scope.
pub(crate) fn code_pieces(theme: &Theme, line: &[(Option<&str>, &'static str)]) -> Vec<Div> {
    line.iter()
        .map(|(scope, text)| {
            let style = scope.and_then(|scope| theme.style_for(scope));
            div()
                .flex_none()
                .text_color(style.map_or(theme.ui.foreground, |style| style.color))
                .when(style.is_some_and(|style| style.bold), |piece| {
                    piece.font_weight(FontWeight::BOLD)
                })
                .when(style.is_some_and(|style| style.italic), |piece| {
                    piece.italic()
                })
                .child(*text)
        })
        .collect()
}

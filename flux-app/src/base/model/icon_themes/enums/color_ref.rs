use gpui::Hsla;

use crate::base::theme::UiColors;

/// A color: a shade of the theme's palette, or a fixed one.
#[derive(Debug, Clone, Copy)]
pub(in crate::base::model::icon_themes) enum ColorRef {
    Token(fn(&UiColors) -> Hsla),
    Fixed(Hsla),
}

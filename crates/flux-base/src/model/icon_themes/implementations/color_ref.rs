use gpui::Hsla;

use crate::model::icon_themes::ColorRef;
use crate::theme::UiColors;

impl ColorRef {
    pub(in crate::model::icon_themes) fn resolve(self, ui: &UiColors) -> Hsla {
        match self {
            ColorRef::Token(token) => token(ui),
            ColorRef::Fixed(color) => color,
        }
    }
}

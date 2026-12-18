use gpui::Hsla;

use crate::base::model::icon_themes::ColorRef;
use crate::base::theme::UiColors;

impl ColorRef {
    pub(in crate::base::model::icon_themes) fn resolve(self, ui: &UiColors) -> Hsla {
        match self {
            ColorRef::Token(token) => token(ui),
            ColorRef::Fixed(color) => color,
        }
    }
}

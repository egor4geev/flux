use crate::base::settings::UiStyle;
use crate::i18n::tr;

/// The looks of the window, in the order of the page and of Quick Switch.
pub const STYLES: [UiStyle; 2] = [UiStyle::Islands, UiStyle::Flat];

/// A look's name.
pub fn style_name(style: UiStyle) -> &'static str {
    match style {
        UiStyle::Islands => tr("Islands"),
        UiStyle::Flat => tr("Flat"),
    }
}

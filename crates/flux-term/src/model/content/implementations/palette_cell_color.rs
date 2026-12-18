use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::Color;

use crate::model::content::{Palette, Rgb};

impl Palette {
    /// A cell color: an override set by the program wins over the palette.
    pub(crate) fn resolve(&self, color: Color, overrides: &Colors) -> Rgb {
        match color {
            Color::Spec(rgb) => rgb.into(),
            Color::Indexed(index) => overrides[index as usize]
                .map(Rgb::from)
                .unwrap_or_else(|| self.indexed(index)),
            Color::Named(named) => self.named(named, overrides),
        }
    }
}

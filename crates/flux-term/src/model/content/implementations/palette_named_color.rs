use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::NamedColor;

use crate::model::content::{Palette, Rgb};

/// Brightness of dim text (SGR 2) relative to its color.
const DIM_FACTOR: f32 = 0.66;

impl Palette {
    pub(super) fn named(&self, named: NamedColor, overrides: &Colors) -> Rgb {
        if let Some(rgb) = overrides[named] {
            return rgb.into();
        }
        let index = named as usize;
        match named {
            NamedColor::Foreground | NamedColor::BrightForeground => self.foreground,
            NamedColor::Background => self.background,
            NamedColor::Cursor => self.cursor,
            NamedColor::DimForeground => self.foreground.scaled(DIM_FACTOR),
            _ if index < 16 => self.ansi[index],
            // DimBlack..DimWhite follow Cursor in the enum.
            _ => {
                let base = index - NamedColor::DimBlack as usize;
                self.ansi[base.min(7)].scaled(DIM_FACTOR)
            }
        }
    }
}

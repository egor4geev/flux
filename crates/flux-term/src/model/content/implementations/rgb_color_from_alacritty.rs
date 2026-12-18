use alacritty_terminal::vte::ansi::Rgb as AnsiRgb;

use crate::model::content::Rgb;

impl From<AnsiRgb> for Rgb {
    fn from(rgb: AnsiRgb) -> Self {
        Self::new(rgb.r, rgb.g, rgb.b)
    }
}

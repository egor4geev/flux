use alacritty_terminal::vte::ansi::Rgb as AnsiRgb;

use crate::model::content::Rgb;

impl From<Rgb> for AnsiRgb {
    fn from(rgb: Rgb) -> Self {
        AnsiRgb {
            r: rgb.r,
            g: rgb.g,
            b: rgb.b,
        }
    }
}

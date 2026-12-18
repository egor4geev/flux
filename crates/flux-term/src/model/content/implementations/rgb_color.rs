use alacritty_terminal::vte::ansi::Rgb as AnsiRgb;

use crate::model::content::Rgb;

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// The same color at `factor` brightness (the dim attribute: SGR 2).
    pub fn scaled(self, factor: f32) -> Self {
        let scale = |c: u8| (f32::from(c) * factor).round().clamp(0., 255.) as u8;
        Self::new(scale(self.r), scale(self.g), scale(self.b))
    }
}

impl From<AnsiRgb> for Rgb {
    fn from(rgb: AnsiRgb) -> Self {
        Self::new(rgb.r, rgb.g, rgb.b)
    }
}

impl From<Rgb> for AnsiRgb {
    fn from(rgb: Rgb) -> Self {
        AnsiRgb {
            r: rgb.r,
            g: rgb.g,
            b: rgb.b,
        }
    }
}

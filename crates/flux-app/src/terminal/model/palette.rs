//! Colors between the theme and flux-term: the terminal's palette from the theme, and a cell's
//! color for drawing.

use flux_term::{Palette, Rgb};
use gpui::Hsla;

use crate::base::theme::Theme;

/// The terminal's palette from the theme (alpha dropped).
pub(crate) fn palette(theme: &Theme) -> Palette {
    let colors = &theme.terminal;
    Palette {
        foreground: rgb(colors.foreground),
        background: rgb(colors.background),
        cursor: rgb(colors.cursor),
        ansi: colors.ansi.map(rgb),
    }
}

fn rgb(color: Hsla) -> Rgb {
    let rgba = color.to_rgb();
    let channel = |c: f32| (c * 255.).round().clamp(0., 255.) as u8;
    Rgb::new(channel(rgba.r), channel(rgba.g), channel(rgba.b))
}

pub(crate) fn color(rgb_color: Rgb) -> Hsla {
    let hex =
        (u32::from(rgb_color.r) << 16) | (u32::from(rgb_color.g) << 8) | u32::from(rgb_color.b);
    gpui::rgb(hex).into()
}

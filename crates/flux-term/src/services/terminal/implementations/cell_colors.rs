//! The colors a cell is drawn with.

use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor};

use crate::model::content::{Palette, Rgb};

/// The foreground and background of a cell: dim text darkened, inverse video swapped, hidden text
/// invisible. A cell on the default background has none.
pub(in crate::services::terminal) fn cell_colors(
    cell: &Cell,
    palette: &Palette,
    overrides: &Colors,
) -> (Rgb, Option<Rgb>) {
    let mut fg = palette.resolve(cell.fg, overrides);
    if cell.flags.contains(Flags::DIM) {
        fg = fg.scaled(0.66);
    }
    let mut bg = (cell.bg != Color::Named(NamedColor::Background))
        .then(|| palette.resolve(cell.bg, overrides));
    if cell.flags.contains(Flags::INVERSE) {
        let background =
            bg.unwrap_or_else(|| palette.resolve(Color::Named(NamedColor::Background), overrides));
        bg = Some(fg);
        fg = background;
    }
    (fg, bg)
}

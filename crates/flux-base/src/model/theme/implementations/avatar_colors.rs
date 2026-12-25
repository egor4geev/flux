//! The colors of people and chats (API 0.5): a plugin names one by a number, the same person has
//! the same one everywhere.

use gpui::{Hsla, Rgba};

use crate::model::theme::UiColors;
use crate::model::theme::implementations::accent::mix;
use crate::model::theme::implementations::ui_colors::contrast;

/// The least contrast of a name on the editor's background (WCAG, text).
const LEAST: f32 = 4.5;

/// How much of a person's color is in what is written in it; the rest is the text's own.
const SHARE: f32 = 0.84;

/// The theme's shade for the color `index` (a larger number wraps).
fn shade(index: u8, ui: UiColors) -> Hsla {
    let shades = [
        ui.orange, ui.amber, ui.violet, ui.green, ui.teal, ui.blue, ui.pink,
    ];
    shades[index as usize % shades.len()]
}

/// The color a person's name and initials are written in: the theme's own shade, brought closer to
/// the text's color until it reads.
pub fn person_color(index: u8, ui: UiColors) -> Hsla {
    let (shade, text) = (Rgba::from(shade(index, ui)), Rgba::from(ui.foreground));
    let mut share = SHARE;
    loop {
        let color = mix(shade, text, share);
        if share <= 0.2 || contrast(color, ui.editor) >= LEAST {
            return color;
        }
        share -= 0.08;
    }
}

/// What is under a person's initials: a light tint of their color.
pub fn person_fill(index: u8, ui: UiColors) -> Hsla {
    UiColors::tint(shade(index, ui), 0.2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Appearance;
    use crate::model::theme::Theme;

    #[test]
    fn a_persons_name_reads_in_every_theme() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            for ui in [Theme::native(appearance).ui, Theme::base(appearance).ui] {
                for index in 0..7 {
                    assert!(contrast(person_color(index, ui), ui.editor) >= LEAST);
                }
                assert_eq!(person_color(0, ui), person_color(7, ui));
            }
        }
    }
}

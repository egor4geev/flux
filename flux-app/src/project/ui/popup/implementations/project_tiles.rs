use std::path::Path;

use gpui::prelude::*;
use gpui::{Div, FontWeight, Hsla, div, px};

use crate::base::theme::{self, UiColors};
use crate::frame::start_screen::display_name;

pub(in crate::project::ui::popup) const TILE_SIZE: f32 = 28.;

/// A project's tile letters, as JetBrains IDEs draw them: the first letters of its first two words
/// ("flux-plugins" → "FP", "MyApp" → "MA"), or of its only word ("flux" → "F").
pub(in crate::project::ui::popup) fn initials(name: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for part in name.split(|c: char| !c.is_alphanumeric()) {
        // camelCase: a capital after a small letter starts a word, and so does the last capital of
        // an acronym before a small letter ("XMLParser" → "XML", "Parser").
        let chars: Vec<char> = part.chars().collect();
        let mut word = String::new();
        for (i, &c) in chars.iter().enumerate() {
            let previous = i.checked_sub(1).map(|p| chars[p]);
            let next = chars.get(i + 1).copied();
            let boundary = c.is_uppercase()
                && previous.is_some_and(|p| {
                    p.is_lowercase() || (p.is_uppercase() && next.is_some_and(char::is_lowercase))
                });
            if boundary && !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            word.push(c);
        }
        if !word.is_empty() {
            words.push(word);
        }
    }
    let letters: String = words
        .iter()
        .take(2)
        .filter_map(|word| word.chars().next())
        .flat_map(char::to_uppercase)
        .collect();
    if letters.is_empty() {
        name.chars()
            .next()
            .map_or("?".to_string(), |c| c.to_string())
    } else {
        letters
    }
}

/// A project's own color, the same in every window and every launch: a shade of the palette chosen
/// by its path (red is left out — it reads as an error).
pub(in crate::project::ui::popup) fn hue(path: &Path, ui: &UiColors) -> Hsla {
    let shades = [
        ui.blue, ui.indigo, ui.violet, ui.pink, ui.orange, ui.amber, ui.lime, ui.green, ui.teal,
        ui.cyan,
    ];
    shades[shade_index(path, shades.len())]
}

/// FNV-1a of the path: stable, unlike the standard hasher's seed.
fn shade_index(path: &Path, count: usize) -> usize {
    let hash = path
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        });
    (hash % count as u64) as usize
}

/// A project's tile, as the popup and the start screen's recent projects draw it (JetBrains IDEs
/// show the same tile in their project widget and on their welcome screen).
pub fn project_tile(path: &Path, ui: &UiColors) -> Div {
    tile(&initials(&display_name(path)), hue(path, ui))
}

/// A colored tile with the project's letters: the backing and the letters are the same shade (as
/// the start screen's tiles).
pub(in crate::project::ui::popup) fn tile(initials: &str, hue: Hsla) -> Div {
    div()
        .flex_none()
        .size(px(TILE_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .bg(UiColors::tint(hue, 0.18))
        .text_size(px(theme::TEXT_SM))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(hue)
        .child(initials.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_take_the_first_letters_of_two_words() {
        assert_eq!(initials("flux"), "F");
        assert_eq!(initials("flux-plugins"), "FP");
        assert_eq!(initials("lsp_sandbox two"), "LS");
        assert_eq!(initials("MyApp"), "MA");
        assert_eq!(initials("XMLParser"), "XP");
        assert_eq!(initials("проект"), "П");
        assert_eq!(initials("~"), "~");
    }

    #[test]
    fn a_project_keeps_its_shade() {
        let path = Path::new("/Users/me/dev/flux");
        assert_eq!(shade_index(path, 10), shade_index(path, 10));
        assert!(shade_index(path, 10) < 10);
        let spread: std::collections::HashSet<usize> = (0..40)
            .map(|n| shade_index(Path::new(&format!("/p/project-{n}")), 10))
            .collect();
        assert!(spread.len() > 5, "{spread:?}");
    }
}

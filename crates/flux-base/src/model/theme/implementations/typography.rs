//! Fonts and sizes: the interface's and the code's fonts, text sizes, the caret's blink.
//!
//! The code's font and its sizes are the user's (Settings → Appearance → Interface): [`apply_code`]
//! puts them where [`code_font`], [`font_size`] and [`line_height`] read them — the editor's geometry
//! asks for them all over, without the app at hand.

use std::sync::RwLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use gpui::App;

use crate::settings::{self, Density};

/// The UI font is the system font (SF Pro on macOS; gpui gives Segoe UI on Windows).
pub const UI_FONT: &str = ".SystemUIFont";

/// Unless the user chose one, the code font is the first installed one from the list ([`apply_code`]): the fonts developers
/// install, then the systems' own — Cascadia Mono comes with Windows 11, Consolas with every
/// Windows.
const CODE_FONTS: [&str; 6] = [
    "JetBrains Mono",
    "JetBrainsMono Nerd Font Mono",
    "SF Mono",
    "Menlo",
    "Cascadia Mono",
    "Consolas",
];

/// The code font when none of the list is found: a monospaced font every copy of the system has.
const FALLBACK_CODE_FONT: &str = if cfg!(windows) { "Consolas" } else { "Menlo" };

/// The code's size when the settings leave it to the density, and the height of its lines.
const CODE_SPACIOUS: (f32, f32) = (13., 22.);

const CODE_COMPACT: (f32, f32) = (12., 19.);

pub const TAB_WIDTH: usize = 4;

/// Padding between the gutter and the text.
pub const TEXT_PADDING: f32 = 8.;

/// How many lines to keep between the cursor and the window edge when auto-scrolling.
pub const SCROLL_MARGIN_LINES: usize = 3;

/// Cursor blink period; `None` means the cursor does not blink.
pub const CURSOR_BLINK: Option<Duration> = Some(Duration::from_millis(500));

/// The height of a terminal's line to the size of its text: denser than the editor's.
const TERMINAL_LINE: f32 = 18. / 13.;

/// UI font sizes (for the [`UI_FONT`] font).
pub const TEXT_XS: f32 = 11.;

pub const TEXT_SM: f32 = 12.;

pub const TEXT_MD: f32 = 13.5;

pub const TEXT_LG: f32 = 15.;

pub const TEXT_XL: f32 = 20.;

/// The sizes in use, in the bits of an `f32`: they are read in every frame, line by line.
static CODE_SIZE: AtomicU32 = AtomicU32::new(CODE_SPACIOUS.0.to_bits());

static CODE_LINE: AtomicU32 = AtomicU32::new(CODE_SPACIOUS.1.to_bits());

static CODE_FONT: RwLock<&'static str> = RwLock::new(FALLBACK_CODE_FONT);

/// Puts the code font and the sizes the settings choose in use: before the first window opens, and
/// whenever they change (then the windows are redrawn). The font is the chosen one if it is
/// installed, otherwise the first installed one from `CODE_FONTS`: without this check, gpui would
/// silently substitute a proportional system font.
pub fn apply_code(cx: &mut App) {
    let appearance = settings::appearance(cx);
    let installed = cx.text_system().all_font_names();
    let family = code_family(appearance.code_font.as_deref(), &installed);
    let (size, line) = code_sizes(appearance.density, appearance.code_size);
    let changed = family != code_font() || size != font_size() || line != line_height();
    if !changed {
        return;
    }
    if family != code_font() {
        // Leaked once per choice: the font's name is asked for as `&'static str` everywhere.
        let family = Box::leak(family.to_string().into_boxed_str());
        *CODE_FONT.write().unwrap_or_else(|lock| lock.into_inner()) = family;
    }
    CODE_SIZE.store(size.to_bits(), Ordering::Relaxed);
    CODE_LINE.store(line.to_bits(), Ordering::Relaxed);
    cx.refresh_windows();
}

/// The family of the code: `chosen` if it is `installed`, otherwise the first installed one Flux
/// knows.
fn code_family<'a>(chosen: Option<&'a str>, installed: &[String]) -> &'a str {
    let there = |family: &str| installed.iter().any(|name| name == family);
    chosen
        .filter(|family| there(family))
        .or_else(|| CODE_FONTS.into_iter().find(|family| there(family)))
        .unwrap_or(FALLBACK_CODE_FONT)
}

/// The size of the code and the height of its line: by the density, or `chosen` with the line in the
/// density's proportion, a whole number of pixels.
fn code_sizes(density: Density, chosen: Option<f32>) -> (f32, f32) {
    let (size, line) = match density {
        Density::Spacious => CODE_SPACIOUS,
        Density::Compact => CODE_COMPACT,
    };
    match chosen {
        Some(chosen) => (chosen, (chosen * line / size).round()),
        None => (size, line),
    }
}

/// The code font: editor, search fields, result rows.
pub fn code_font() -> &'static str {
    *CODE_FONT.read().unwrap_or_else(|lock| lock.into_inner())
}

/// The size of the code.
pub fn font_size() -> f32 {
    f32::from_bits(CODE_SIZE.load(Ordering::Relaxed))
}

/// The height of a line of the code.
pub fn line_height() -> f32 {
    f32::from_bits(CODE_LINE.load(Ordering::Relaxed))
}

/// The size of a terminal's text: the code's.
pub fn terminal_font_size() -> f32 {
    font_size()
}

/// The height of a terminal's line.
pub fn terminal_line_height() -> f32 {
    (terminal_font_size() * TERMINAL_LINE).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_is_sized_by_the_density_unless_chosen() {
        assert_eq!(code_sizes(Density::Spacious, None), (13., 22.));
        assert_eq!(code_sizes(Density::Compact, None), (12., 19.));
        assert_eq!(code_sizes(Density::Spacious, Some(16.)), (16., 27.));
        assert_eq!(code_sizes(Density::Compact, Some(16.)), (16., 25.));
    }

    #[test]
    fn a_font_that_is_not_installed_gives_way() {
        let installed = ["Menlo".to_string(), "SF Mono".to_string()];
        assert_eq!(code_family(Some("Menlo"), &installed), "Menlo");
        assert_eq!(code_family(Some("Gone"), &installed), "SF Mono");
        assert_eq!(code_family(None, &installed), "SF Mono");
        assert_eq!(code_family(None, &[]), FALLBACK_CODE_FONT);
    }
}

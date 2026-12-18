//! Fonts and sizes: the interface's and the code's fonts, text sizes, the caret's blink.

use std::sync::OnceLock;
use std::time::Duration;

use gpui::App;

/// The UI font is the system font (SF Pro on macOS; gpui gives Segoe UI on Windows).
pub const UI_FONT: &str = ".SystemUIFont";

/// The code font is the first installed one from the list ([`init_fonts`]): the fonts developers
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

pub const FONT_SIZE: f32 = 14.;

pub const LINE_HEIGHT: f32 = 21.;

pub const TAB_WIDTH: usize = 4;

/// Padding between the gutter and the text.
pub const TEXT_PADDING: f32 = 8.;

/// How many lines to keep between the cursor and the window edge when auto-scrolling.
pub const SCROLL_MARGIN_LINES: usize = 3;

/// Cursor blink period; `None` means the cursor does not blink.
pub const CURSOR_BLINK: Option<Duration> = Some(Duration::from_millis(500));

/// Terminal text: the code font, a little smaller and denser than the editor's.
pub const TERMINAL_FONT_SIZE: f32 = 13.;

pub const TERMINAL_LINE_HEIGHT: f32 = 18.;

/// UI font sizes (for the [`UI_FONT`] font).
pub const TEXT_XS: f32 = 11.;

pub const TEXT_SM: f32 = 12.;

pub const TEXT_MD: f32 = 13.;

pub const TEXT_LG: f32 = 15.;

pub const TEXT_XL: f32 = 20.;

static CODE_FONT: OnceLock<&'static str> = OnceLock::new();

/// Picks the code font: the first installed one from [`CODE_FONTS`]. Without this check, gpui would
/// silently substitute a proportional system font.
pub fn init_fonts(cx: &App) {
    let installed = cx.text_system().all_font_names();
    let family = CODE_FONTS
        .into_iter()
        .find(|family| installed.iter().any(|name| name == family))
        .unwrap_or(FALLBACK_CODE_FONT);
    CODE_FONT.set(family).ok();
}

/// The code font: editor, search fields, result rows.
pub fn code_font() -> &'static str {
    CODE_FONT.get().copied().unwrap_or(FALLBACK_CODE_FONT)
}

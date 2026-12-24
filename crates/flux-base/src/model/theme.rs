//! The theme is data: UI colors and highlight scope styles. It is set globally (`cx.set_global`)
//! and read via [`Theme::get`] and [`Theme::ui`]. The fonts and the code's sizes come from the
//! settings ([`apply_fonts`]); tab width and blinking are constants. None of them is part of the
//! theme.
//!
//! UI colors are the design system's tokens (wiki: "Design System"): glass surfaces (window frame,
//! islands, popovers), text at three levels, accent, states, and a palette of shades that carry
//! meaning (file types, categories, counters). Components are in `base/ui.rs`.
//!
//! Stage 8.3: themes are data in files (`docs/themes.md`), brought by plugins (`[[themes]]`): the
//! bundled `flux.themes` has Native, Flux Night and Flux Day, and each of the other palettes of
//! Flux ([`PALETTES`], a light and a dark theme each) is a bundled plugin of its own that can be
//! turned off. [`load_plugin_themes`] reads the themes of the turned-on plugins, [`apply`] puts the
//! chosen one (Settings → Appearance → Theme, or the light / dark one when it follows macOS) into
//! the global [`Theme`]; [`preview`] shows another one for a moment (Quick Switch). Native from the
//! code, of the same appearance, stands in for a chosen theme that is gone; Flux Night and Flux Day
//! stay the bases of the plugins' themes ([`Theme::base`]).
//!
//! Release 0.10.0: people choose a [`Scheme`] — a light and a dark theme that go together
//! ([`schemes`]) — and may give every theme an accent (the system's, a color of their own) and the
//! code the colors of another scheme ([`code_color_sets`]); [`apply`] lays both over the theme.

/// The structs, one per file.
mod structs {
    pub(super) mod palette;
    pub(super) mod scheme;
    pub(super) mod syntax_style;
    pub(super) mod terminal_colors;
    pub(super) mod theme;
    pub(super) mod theme_file;
    pub(super) mod themes;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod accent;
    pub(super) mod avatar_colors;
    pub(super) mod code_colors;
    pub(super) mod palettes;
    pub(super) mod schemes;
    pub(super) mod system_appearance;
    pub(super) mod theme;
    pub(super) mod theme_choice;
    pub(super) mod theme_files;
    pub(super) mod themes;
    pub(super) mod typography;
    pub(super) mod ui_colors;
}

pub use implementations::accent::system_accent;
pub use implementations::accent::system_accent_may_have_changed;
pub use implementations::avatar_colors::avatar_color;
pub use implementations::code_colors::MONO;
pub use implementations::code_colors::code_color_sets;
pub use implementations::palettes::NATIVE_DARK;
pub use implementations::palettes::NATIVE_LIGHT;
pub use implementations::palettes::PALETTES;
pub use implementations::palettes::fix_appearance;
pub use implementations::palettes::followed_pair;
pub use implementations::palettes::palette_of;
pub use implementations::palettes::select_palette;
pub use implementations::palettes::select_with_pair;
pub use implementations::palettes::toggle_appearance;
pub use implementations::schemes::schemes;
pub use implementations::schemes::select_scheme;
pub use implementations::system_appearance::set_sync_with_os;
pub use implementations::system_appearance::system_appearance;
pub use implementations::system_appearance::system_appearance_changed;
pub use implementations::theme_choice::FLUX_DAY;
pub use implementations::theme_choice::FLUX_NIGHT;
pub use implementations::theme_choice::apply;
pub use implementations::theme_choice::available;
pub use implementations::theme_choice::by_name;
pub use implementations::theme_choice::chosen;
pub use implementations::theme_choice::load_plugin_themes;
pub use implementations::theme_choice::preview;
pub use implementations::theme_choice::same_theme;
pub use implementations::theme_choice::select;
pub use implementations::theme_choice::select_for;
pub use implementations::theme_choice::with_surfaces_for;
pub use implementations::theme_files::parse_theme;
pub use implementations::typography::CURSOR_BLINK;
pub use implementations::typography::SCROLL_MARGIN_LINES;
pub use implementations::typography::TAB_WIDTH;
pub use implementations::typography::TEXT_LG;
pub use implementations::typography::TEXT_MD;
pub use implementations::typography::TEXT_PADDING;
pub use implementations::typography::TEXT_SM;
pub use implementations::typography::TEXT_XL;
pub use implementations::typography::TEXT_XS;
pub use implementations::typography::apply_fonts;
pub use implementations::typography::code_font;
pub use implementations::typography::font_size;
pub use implementations::typography::line_height;
pub use implementations::typography::terminal_font_size;
pub use implementations::typography::terminal_line_height;
pub use implementations::typography::ui_font;
pub use structs::palette::Palette;
pub use structs::scheme::Scheme;
pub use structs::syntax_style::SyntaxStyle;
pub use structs::terminal_colors::TerminalColors;
pub use structs::theme::Theme;

#[cfg(target_os = "macos")]
use implementations::system_appearance::appkit;
use implementations::theme_files::{
    FLUX_DAY_FILE, FLUX_NIGHT_FILE, NATIVE_DARK_FILE, NATIVE_LIGHT_FILE, parse_base,
};
use implementations::ui_colors::contrast;
use structs::theme_file::ThemeFile;
use structs::themes::Themes;

pub use crate::api::{Appearance, ThemeInfo};

pub use implementations::ui_colors::{UI_TOKENS, UiColors};

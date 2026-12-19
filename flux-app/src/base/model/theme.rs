//! The theme is data: UI colors and highlight scope styles. It is set globally (`cx.set_global`)
//! and read via [`Theme::get`] and [`Theme::ui`]. Font metrics, tab width, and blinking are
//! constants: they are future settings, not part of the theme.
//!
//! UI colors are the design system's tokens (wiki: "Design System"): glass surfaces (window frame,
//! islands, popovers), text at three levels, accent, states, and a palette of shades that carry
//! meaning (file types, categories, counters). Components are in `base/ui.rs`.
//!
//! Stage 8.3: themes are data in files (`docs/themes.md`), brought by plugins (`[[themes]]`): the
//! bundled `flux.themes` has Flux Night and Flux Day. [`load_plugin_themes`] reads the themes of the
//! turned-on plugins, [`apply`] puts the chosen one (Settings → Appearance → Theme, or the light /
//! dark one when it follows macOS) into the global [`Theme`]; [`preview`] shows another one for a
//! moment (Quick Switch). Flux Night from the code is the fallback when the chosen theme is gone.

/// The structs, one per file.
mod structs {
    pub(super) mod syntax_style;
    pub(super) mod terminal_colors;
    pub(super) mod theme;
    pub(super) mod theme_file;
    pub(super) mod themes;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod avatar_colors;
    pub(super) mod system_appearance;
    pub(super) mod theme;
    pub(super) mod theme_choice;
    pub(super) mod theme_files;
    pub(super) mod themes;
    pub(super) mod typography;
    pub(super) mod ui_colors;
}

pub use implementations::avatar_colors::avatar_color;
pub use implementations::system_appearance::set_sync_with_os;
pub use implementations::system_appearance::system_appearance;
pub use implementations::system_appearance::system_appearance_changed;
pub use implementations::theme_choice::FLUX_DAY;
pub use implementations::theme_choice::FLUX_NIGHT;
pub use implementations::theme_choice::apply;
pub use implementations::theme_choice::available;
pub use implementations::theme_choice::by_name;
pub use implementations::theme_choice::load_plugin_themes;
pub use implementations::theme_choice::preview;
pub use implementations::theme_choice::same_theme;
pub use implementations::theme_choice::select;
pub use implementations::theme_choice::select_for;
pub use implementations::theme_choice::with_surfaces_for;
pub use implementations::theme_files::parse_theme;
pub use implementations::typography::CURSOR_BLINK;
pub use implementations::typography::FONT_SIZE;
pub use implementations::typography::LINE_HEIGHT;
pub use implementations::typography::SCROLL_MARGIN_LINES;
pub use implementations::typography::TAB_WIDTH;
pub use implementations::typography::TERMINAL_FONT_SIZE;
pub use implementations::typography::TERMINAL_LINE_HEIGHT;
pub use implementations::typography::TEXT_LG;
pub use implementations::typography::TEXT_MD;
pub use implementations::typography::TEXT_PADDING;
pub use implementations::typography::TEXT_SM;
pub use implementations::typography::TEXT_XL;
pub use implementations::typography::TEXT_XS;
pub use implementations::typography::UI_FONT;
pub use implementations::typography::code_font;
pub use implementations::typography::init_fonts;
pub use structs::syntax_style::SyntaxStyle;
pub use structs::terminal_colors::TerminalColors;
pub use structs::theme::Theme;

#[cfg(target_os = "macos")]
use implementations::system_appearance::appkit;
use implementations::theme_files::{FLUX_DAY_FILE, FLUX_NIGHT_FILE, parse_base};
use structs::theme_file::ThemeFile;
use structs::themes::Themes;

pub(crate) use crate::base::api::{Appearance, ThemeInfo};

pub use implementations::ui_colors::{UI_TOKENS, UiColors};

//! The look (the guide's second slide): the theme — Flux's own and the catalog's, a card each
//! drawn in its colors, one click shows it (a theme of the catalog is installed first) — Sync with
//! OS, the look of the window (Islands or Flat) and the scale. Everything applies at once, to the
//! guide too.
//!
//! The catalog's themes aren't installed yet, so their colors are read from their packages (a few
//! kilobytes each) in the background when the slide first shows: their cards are drawn as the
//! installed ones are. A click installs the plugin quietly (it asks for no permissions) and then
//! shows the theme.

/// The enums, one per file.
mod enums {
    pub(super) mod source;
}
/// The structs, one per file.
mod structs {
    pub(super) mod card;
    pub(super) mod catalog_themes;
}
/// The code: the catalog themes' global, the slide, the theme cards, reading the catalog's themes,
/// choosing a theme, the window's look and the scale.
mod implementations {
    pub(super) mod catalog_reading;
    mod catalog_themes;
    pub(super) mod slide;
    pub(super) mod theme_cards;
    pub(super) mod theme_choice;
    pub(super) mod window_look;
}

use enums::source::Source;
use implementations::catalog_reading::{catalog_theme_plugins, read_catalog_themes};
pub use implementations::slide::render;
use implementations::theme_cards::themes_section;
use implementations::theme_choice::{choose, install_and_choose};
use implementations::window_look::{scale_section, style_section};
use structs::card::Card;
use structs::catalog_themes::CatalogThemes;

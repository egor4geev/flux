//! Settings → Appearance (stage 8.3): the pages Theme (the themes of the plugins, Sync with OS),
//! Interface (the look of the window and its scale, part 10.4), File Icons (the sets of the
//! plugins) and Language (System, English, Русский). Themes and icon sets of plugins are choices on
//! these pages, not pages of their own.
//!
//! - **Theme**: a card per theme, drawn in that theme's own colors (a small window with the tree and
//!   a few lines of code), grouped into dark and light ones. A click shows the theme at once. With
//!   Sync with OS on, each group chooses the theme for its macOS appearance (as the preferred light
//!   and dark themes of JetBrains IDEs).
//! - **Interface**: the look of the window — Islands or Flat, a card each with a small window drawn
//!   that way in the theme's colors, a click applies it to every window ([`ui::set_style`](crate::base::components::set_style)) — and
//!   the scale of everything in it, as Zoom IDE of JetBrains IDEs ([`ui_scale`](crate::base::ui_scale)).
//! - **File Icons**: a row per set with a few of its icons; a click puts it in use.
//! - **Language**: the interface language, at once ([`set_language`]).

/// The enums, one per file.
mod enums {
    pub(super) mod page;
}
/// The structs, one per file.
mod structs {
    pub(super) mod appearance_page;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod appearance_page;
    pub(super) mod cards;
    pub(super) mod controls;
    pub(super) mod interface;
    pub(super) mod language;
    mod page;
    pub(super) mod previews;
}

pub(crate) use enums::page::Page;
use implementations::cards::{card_base, card_check, card_selection};
use implementations::controls::{header, marketplace_link, plugin_name, switch_row};
use implementations::interface::scale_step;
pub(crate) use implementations::interface::{STYLES, style_name};
pub(crate) use implementations::language::{apply_language, set_language};
pub(crate) use implementations::previews::{sample_icons, style_preview, theme_preview};
pub(crate) use structs::appearance_page::AppearancePage;

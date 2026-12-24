//! Sets of file icons (stage 8.3, ADR-032), as icon themes in Zed and icon packs in JetBrains IDEs:
//! a plugin's `[[icon-themes]]` file maps file names, name prefixes and extensions to its SVGs and
//! colors (`docs/icon-themes.md`); Settings → Appearance → File Icons chooses one. Flux's own set is
//! the bundled plugin `flux.icons`. A language plugin may give its files an icon of its own (`icon`
//! of `[[languages]]`): used when the chosen set has none for the file.
//!
//! A file's icon, in order: the set's exact file name, its name prefix, its extension (compound ones
//! like `d.ts` first), the language plugins' icon, the set's default; none of them — Flux's plain
//! icon ([`crate::icons::file_icon`]). A color is a shade of the theme's palette, so a monochrome
//! set follows the light and dark themes; an entry without a color is a full-color SVG.
//!
//! The chosen set is kept for the whole process, not per window: [`crate::icons::file_icon`] asks
//! [`resolve_file`] without a context, on every row of every list, so everything is looked up in
//! maps made when the set is read.

/// The enums, one per file.
mod enums {
    pub(super) mod color_ref;
}
/// The structs, one per file.
mod structs {
    pub(super) mod defaults;
    pub(super) mod entry;
    pub(super) mod icon_theme;
    pub(super) mod language_icon;
    pub(super) mod rules;
    pub(super) mod state;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod color_ref;
    pub(super) mod entry;
    pub(super) mod icon_resolution;
    pub(super) mod icon_samples;
    pub(super) mod icon_theme;
    pub(super) mod icon_theme_choice;
    pub(super) mod icon_theme_loading;
    pub(super) mod rules;
}

pub use implementations::icon_resolution::resolve_file;
pub use implementations::icon_resolution::resolve_folder;
pub use implementations::icon_samples::sample_icons;
pub use implementations::icon_theme_choice::FLUX_ICONS;
pub use implementations::icon_theme_choice::active;
pub use implementations::icon_theme_choice::apply;
pub use implementations::icon_theme_choice::available;
pub use implementations::icon_theme_choice::select;
pub use implementations::icon_theme_loading::load_plugin_icons;
pub use implementations::icon_theme_loading::parse_icon_theme;
pub use structs::icon_theme::IconTheme;
pub use structs::language_icon::LanguageIcon;

use enums::color_ref::ColorRef;
use implementations::icon_resolution::{folder_with, resolve_with};
use implementations::icon_theme_choice::STATE;
#[cfg(test)]
use implementations::icon_theme_loading::add_language_icon;
use structs::defaults::Defaults;
use structs::entry::Entry;
use structs::rules::Rules;
use structs::state::State;

pub use crate::api::IconThemeInfo;

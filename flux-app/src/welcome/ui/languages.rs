//! The languages (the guide's fourth slide): a tile per language of the catalog, the ones found on
//! this Mac chosen beforehand; Continue installs the chosen ones' plugins in the background, with
//! their progress on the tiles. JavaScript and TypeScript come with Flux.
//!
//! "Found" means a toolchain's program is on the login shell's PATH or in its usual home (`cargo`,
//! `go`, a `python3` that isn't macOS's stub…); nothing is run. The language server isn't installed
//! here: Flux brings it when the first file of the language opens (Settings → Language Servers).

/// The enums, one per file.
mod enums {
    pub(super) mod tile_state;
}
/// The structs, one per file.
mod structs {
    pub(super) mod catalog;
    pub(super) mod language;
    pub(super) mod languages_step;
}
/// The code: the slide's methods and view, the icons' shades, looking for toolchains on this Mac.
mod implementations {
    pub(super) mod languages_step;
    pub(super) mod shades;
    pub(super) mod toolchain_search;
}

use enums::tile_state::TileState;
#[cfg(test)]
use implementations::languages_step::ORDER;
use implementations::shades::shade;
use implementations::toolchain_search::{
    EVERYWHERE, found_on_this_mac, is_program, preselected, search_dirs,
};
use structs::catalog::Catalog;
use structs::language::Language;
pub use structs::languages_step::LanguagesStep;

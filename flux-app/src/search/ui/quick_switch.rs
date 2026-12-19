//! Quick Switch (⌃`, stage 8.3), as Quick Switch Scheme in JetBrains IDEs: a popup to switch the
//! theme, the look of the window (Islands or Flat, part 10.4), the file icons or the interface
//! language without opening Settings; moving through the themes shows each of them right away.
//!
//! The first level lists what can be switched, with the current choice of each; ↵ or → opens one,
//! ← or Esc goes back (a theme being looked at goes back to the chosen one), ↵ on a choice applies it
//! and closes the popup. Digits pick a row, as the numbered rows of JetBrains' popup. The palette
//! offers the levels directly: Select Theme, Select Interface Style, Select File Icons, Select
//! Language.

/// The enums, one per file.
mod enums {
    pub(super) mod level;
    pub(super) mod theme_choice;
}
/// The structs, one per file.
mod structs {
    pub(super) mod row;
    pub(super) mod switch_popup;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    pub(super) mod bindings;
    pub(super) mod navigation;
    mod switch_popup;
}

use enums::level::Level;
use enums::theme_choice::ThemeChoice;
use implementations::bindings::{Back, Confirm, Dismiss, Open, SelectNext, SelectPrevious};
pub(crate) use implementations::bindings::{Toggle, init, workspace_actions};
#[cfg(test)]
use implementations::navigation::page_of;
use implementations::navigation::{digit_row, level_title, theme_choice};
use structs::row::Row;
use structs::switch_popup::QuickSwitch;

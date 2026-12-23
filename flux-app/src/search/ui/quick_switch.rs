//! Quick Switch (⌃`, stage 8.3): a popup to switch how Flux looks without opening Settings — the
//! theme, light or dark, the landscape, the look of the window (Islands or Flat, part 10.4), the
//! density of rows, the scale, the file icons — and the interface language.
//!
//! The first level lists what can be switched, with the current choice of each; ↵ or → opens one,
//! ← or Esc goes back, ↵ on a choice applies it and closes the popup. Digits pick a row. Moving
//! through the choices shows each of them in the window right away; leaving without a choice brings
//! back what was ([`Kept`]). The palette offers the levels directly: Select Theme, Select Landscape,
//! Select Density, Select Scale, Select Interface Style, Select File Icons, Select Language.

/// The enums, one per file.
mod enums {
    pub(super) mod level;
    pub(super) mod theme_choice;
}
/// The structs, one per file.
mod structs {
    pub(super) mod kept;
    pub(super) mod row;
    pub(super) mod switch_popup;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    pub(super) mod bindings;
    pub(super) mod choices;
    mod kept;
    mod level_rows;
    pub(super) mod navigation;
    mod popup_view;
    mod switch_popup;
}

use enums::level::Level;
use enums::theme_choice::ThemeChoice;
use implementations::bindings::{Back, Confirm, Dismiss, Open, SelectNext, SelectPrevious};
pub(crate) use implementations::bindings::{Toggle, init, workspace_actions};
use implementations::choices::{APPEARANCES, DENSITIES, LANGUAGES, LEVELS};
use implementations::navigation::{digit_row, level_title, other_theme, theme_choice};
use structs::kept::Kept;
use structs::row::Row;
use structs::switch_popup::QuickSwitch;

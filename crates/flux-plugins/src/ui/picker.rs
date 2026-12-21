//! `picker` (plugin API 0.3, part 10.3): a plugin's popup list, drawn as Flux's own (Open Task, the
//! branches): a search field over grouped items with icons, details and badges — or a short menu
//! without one (a status's transitions, the day's meetings). Flux filters the items by the query
//! (fuzzy, as the palette; the groups stay in their order), or a `live-query` plugin searches
//! itself (`picker-query`, after the typing rests; `update` with a spinner while it looks). It opens
//! under the title bar, above one of the plugin's status bar items or under an element of its tool
//! window — at the window's top when that isn't on screen. One whose item isn't drawn yet waits for
//! it unseen (its query already takes the keys) and grows out of it once it is.
//!
//! Every picker is answered exactly once with `picker-chosen`: the chosen item's key (↵, a click),
//! or none — Esc, a click outside, `picker.close`, the plugin's (or another) new picker, a dialog in
//! the way. The answer goes when the popup's entity is released, so no way of closing it is missed.

/// The enums, one per file.
mod enums {
    pub(super) mod row;
}
/// The structs, one per file.
mod structs {
    pub(super) mod plugin_picker;
    pub(super) mod status_item_bounds;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod options;
    pub(super) mod placement;
    mod plugin_picker;
    mod status_item_bounds;
}

use enums::row::Row;
use implementations::options::{label_of, label_text, rows};
use implementations::placement::MENU_ROW_HEIGHT;
pub(crate) use implementations::placement::record_status_items;
pub use implementations::placement::{anchor_point, needed_height};
pub use structs::plugin_picker::PluginPicker;
use structs::status_item_bounds::StatusItemBounds;

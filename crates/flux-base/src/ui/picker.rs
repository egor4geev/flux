//! A selection list with a query field: the foundation of the command palette and file search.
//!
//! [`Picker`] owns the field ([`TextInput`](crate::input::TextInput)), the selected row, scrolling, and the keys; what to
//! search for and how to draw a row is up to the [`PickerDelegate`]. Shown as an overlay window:
//! `Workspace::toggle_modal(window, cx, |window, cx| Picker::new(..))`.
//!
//! A delegate may also (part 10.3, the plugins' popups): have rows that can't be selected (a
//! group's heading), drop the query field (a short menu: ↑↓ ↵ Esc), say it is still looking (a
//! pulsing dot), set its width and row height, hide the footer, wait unseen for its place.
//!
//! Motion (`crate::motion`): the list's height glides when its items change on their own — a
//! project still being walked, a plugin's new items, loading → loaded; what the typing changes
//! comes at once.

/// The structs, one per file.
mod structs {
    pub(super) mod list_height;
    pub(super) mod picker;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod match_highlight;
    pub(super) mod picker;
    pub(super) mod picker_keys;
}

pub use implementations::match_highlight::byte_ranges;
pub use implementations::match_highlight::highlighted_text;
pub use implementations::picker::FOOTER_HEIGHT;
pub use implementations::picker::HEADER_HEIGHT;
pub use implementations::picker::LIST_INSET;
pub use implementations::picker::MAX_VISIBLE_ROWS;
pub use implementations::picker::PICKER_WIDTH;
pub use implementations::picker::ROW_HEIGHT;
pub use implementations::picker::picker_heading;
pub use implementations::picker_keys::Confirm;
pub use implementations::picker_keys::DeleteSelected;
pub use implementations::picker_keys::Dismiss;
pub use implementations::picker_keys::SelectFirst;
pub use implementations::picker_keys::SelectLast;
pub use implementations::picker_keys::SelectNext;
pub use implementations::picker_keys::SelectNextPage;
pub use implementations::picker_keys::SelectPrevious;
pub use implementations::picker_keys::SelectPreviousPage;
pub use implementations::picker_keys::init;
pub use structs::picker::Picker;

use structs::list_height::ListHeight;

pub use crate::api::PickerDelegate;

//! Context menu (right mouse button): a list of items over the window at the mouse cursor.
//!
//! [`ContextMenu`] is a view with its own focus: ↑/↓, ↵, ⎋ work right away. The owner draws it on
//! top of everything at the click point ([`ContextMenu::overlay`]) and closes it on
//! [`DismissEvent`](gpui::DismissEvent): an item is chosen, Esc is pressed, or the user clicks outside. An item is a
//! gpui action: before dispatching it, focus returns to where it was before the menu
//! (`dispatch_action` takes the focus at the moment of the call, as in the command palette), so the
//! action is received by whoever opened the menu. The shortcuts on the right come from the keymap
//! of that same place.
//!
//! Submenus ([`ContextMenu::submenu`]) work as in JetBrains IDEs: an item with ▸ opens its child
//! menu to the right (to the left at the window's edge) after the pointer rests on it, on a click,
//! → or ↵; ← and Esc close the child, its parent item stays highlighted while it is open. The child
//! is drawn by the same view, so the focus (and the owner's focus-out handling) stays with the
//! menu.
//!
//! Motion (`crate::motion`): the menu grows out of its click — the point itself, wherever the
//! window's edges pushed the menu — and a submenu out of its item's edge. A submenu is laid out
//! unseen the frame it opens, so its side is chosen by its real width and it grows right where it
//! stays; when it closes, it fades out toward that edge, taking no input. An owner that draws
//! [`ContextMenu::slot`] in every frame, open or not, also gets the menu's exit: the menu it
//! dropped fades out toward its click, taking no input.

/// The enums, one per file.
mod enums {
    pub(super) mod item;
}
/// The structs, one per file.
mod structs {
    pub(super) mod context_menu;
    pub(super) mod geometry;
    pub(super) mod menu_slot;
    pub(super) mod open;
    pub(super) mod shown_child;
    pub(super) mod slot_state;
    pub(super) mod submenu;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod context_menu;
    pub(super) mod item;
    pub(super) mod menu_geometry;
    pub(super) mod menu_items;
    pub(super) mod menu_keys;
    pub(super) mod menu_slot;
    pub(super) mod submenu;
}

pub use implementations::context_menu::MENU_MIN_WIDTH;
pub use implementations::menu_keys::Cancel;
pub use implementations::menu_keys::Confirm;
pub use implementations::menu_keys::SelectChild;
pub use implementations::menu_keys::SelectNext;
pub use implementations::menu_keys::SelectParent;
pub use implementations::menu_keys::SelectPrevious;
pub use implementations::menu_keys::init;
pub use structs::context_menu::ContextMenu;
pub use structs::submenu::Submenu;

use enums::item::Item;
use implementations::context_menu::MENU_PADDING;
use implementations::menu_geometry::{child_origin, place, step, to_run};
use implementations::menu_items::{has_marks, push_separator, set_danger, set_icon};
use structs::geometry::Geometry;
use structs::menu_slot::{MenuSlot, Shown};
use structs::open::Open;
use structs::shown_child::ShownChild;
use structs::slot_state::SlotState;

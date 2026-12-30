//! The frame of a dialog, a sheet: an icon, a title and a ✕, the body, a strip of buttons under a line. The dialogs of
//! Git, the dialog with a field ([`crate::input_dialog`]) and the questions of Flux ([`crate::dialog`]) are drawn in it;
//! a window with lists and panes of its own stands on [`window`](crate::components::window) instead.
//!
//! ```text
//! Sheet::new(IconName::Merge, trf("Merge into “{0}”", &[&branch]))
//!     .keys("MergeDialog", &self.focus)
//!     .child(sheet::pair((IconName::Branch, from), (IconName::Branch, branch), ui))
//!     .child(sheet::option("merge", tr("Merge"), Some(hint), self.how == How::Merge, ui).on_click(…))
//!     .child(sheet::check("tags", tr("Push tags"), None, self.tags, ui).on_click(…))
//!     .cancel(tr("Cancel"), cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
//!     .button(SheetButton::main(tr("Merge"), cx.listener(…)).enabled(self.ready()))
//!     .draw(window, cx)
//!     .on_action(cx.listener(…)) // the dialog's own Confirm and Dismiss
//! ```
//!
//! Keys. The dialog binds ↵ and ⎋ in its own key context and has the focus itself, or its field has. ↑ and ↓ choose
//! among the options, if it has them. Tab and ⇧Tab ([`FocusNext`], [`FocusPrevious`]) walk the checks and the buttons
//! and a field made with [`TextInput::in_dialog`](crate::input::TextInput::in_dialog); ↵ and Space press what the ring is
//! on. The mouse leaves the focus where it is, so clicks on the checks keep typing in the field.

/// The enums, one per file.
mod enums {
    pub(super) mod sheet_tone;
}
/// The structs, one per file.
mod structs {
    pub(super) mod sheet;
    pub(super) mod sheet_button;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod controls;
    pub(super) mod parts;
    pub(super) mod sheet;
    pub(super) mod sheet_button;
    pub(super) mod sheet_tone;
    pub(super) mod walking;
}

pub use enums::sheet_tone::SheetTone;
pub use implementations::controls::{check, option};
pub use implementations::parts::{field, list, list_row, note, pair, text};
pub use implementations::sheet::{MARK, MIDDLE, WIDE, WIDTH, head};
pub use implementations::walking::{FocusNext, FocusPrevious, SHEET, init, stop, walked};
pub use structs::sheet::Sheet;
use structs::sheet_button::OnClick;
pub use structs::sheet_button::SheetButton;

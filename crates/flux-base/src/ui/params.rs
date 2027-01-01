//! The rows of Settings: a parameter ([`Param`](crate::params::Param)) with its name, hint and control, the point of a
//! changed one and the way back to its default. Used by the pages of Flux, of the editor and of the
//! plugins, by the search of Settings and by the list of the changed parameters.
//!
//! # How to make a page
//!
//! 1. Describe the parameters: a function that gives `Vec<Param>` from the settings as they are now. Leave
//!    out what makes no sense now; dim what can't be changed yet with [`Param::enabled`](crate::params::Param::enabled).
//!    Name the sections with [`Param::heading`](crate::params::Param::heading).
//! 2. Draw them: `ParamList::new(params(cx))`. It makes the sections, the cards and the rows. Everything
//!    typed is kept by the rows themselves: a page has no fields, no subscriptions, no drafts.
//! 3. Add what is not a parameter: [`ParamList::after`] puts a [`Line`] (a fact, a button) under a row in
//!    its card, [`ParamList::side`] a [`link`] beside a heading, [`ParamList::under`] anything below a
//!    section's cards ([`note`], a preview), [`ParamList::over`] above them, [`ParamList::own`] and
//!    [`ParamList::own_wide`] the control of a parameter the page draws itself (`Control::Own`),
//!    [`ParamList::wide`] gives a long text the whole width.
//! 4. A part that is only the page's own: [`Section`] with [`card`]s of [`Line`]s. Put the parts in a
//!    [`column`], it keeps the distance between them. A row the page draws itself (a line of a table) begins
//!    with a [`place`] and ends with a [`reset_button`] while its parameter is changed. [`ParamControl`] is
//!    a parameter's control without a row.
//!
//! ```text
//! column()
//!     .child(
//!         ParamList::new(params(cx))
//!             .side(colors, link("more-themes", more, ui).on_click(…)) // `colors` — the heading
//!             .own("appearance.accent", swatches)
//!             .after("appearance.accent", Line::new(preview).control(button))
//!             .under(colors, note(where_themes_come_from, ui)),
//!     )
//!     .child(Section::new(servers).child(card(rows, ui)))
//! ```
//!
//! # Where a link leads
//!
//! [`lead_to`] scrolls to a place of the page, flashes it and focuses its control. A parameter's row is such a
//! place by itself, under the parameter's id; [`Line::place`] and [`place`] make one of anything else (what
//! the search finds as an [`Extra`](crate::params::Extra)). A view in another crate needs nothing for it: the
//! place finds the request itself when it is drawn.
//!
//! # Typed values
//!
//! A text is saved on ↵, when the focus leaves it and after a pause; so is one left behind by closing the page.
//! What can't be saved ([`Param::check`](crate::params::Param::check), a number out of its limits) stays in the
//! field with the reason under it. While the user types, the field doesn't follow the settings.

/// The enums, one per file.
mod enums {
    pub(super) mod field_input;
    pub(super) mod item;
    pub(super) mod row_kind;
    pub(super) mod slot;
    pub(super) mod state;
}
/// The structs, one per file.
mod structs {
    pub(super) mod choose;
    pub(super) mod corners;
    pub(super) mod field;
    pub(super) mod line;
    pub(super) mod list_field;
    pub(super) mod list_item;
    pub(super) mod param_control;
    pub(super) mod param_list;
    pub(super) mod param_row;
    pub(super) mod place;
    pub(super) mod row_state;
    pub(super) mod secret_field;
    pub(super) mod section;
    pub(super) mod target;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod cards;
    pub(super) mod choice_menu;
    pub(super) mod controls;
    pub(super) mod corners;
    pub(super) mod field;
    pub(super) mod item;
    pub(super) mod keys;
    pub(super) mod line;
    pub(super) mod list_field;
    mod param_control;
    pub(super) mod param_list;
    pub(super) mod param_row;
    pub(super) mod place;
    pub(super) mod row_state;
    pub(super) mod secret_field;
    pub(super) mod section;
    pub(super) mod state;
    pub(super) mod target;
    pub(super) mod texts;
}

pub use enums::item::Item;
pub use implementations::cards::{card, column, grid};
pub use implementations::keys::{FocusNext, FocusPrevious, by_keys, by_tab, keyboard};
pub use implementations::param_row::reset_button;
pub use implementations::target::{lead_to, place};
pub use implementations::texts::{link, marked, note};
pub use structs::line::Line;
pub use structs::param_control::ParamControl;
pub use structs::param_list::ParamList;
pub use structs::param_row::ParamRow;
pub use structs::section::Section;

use enums::field_input::FieldInput;
use enums::row_kind::RowKind;
use enums::slot::Slot;
use enums::state::State;
use structs::choose::Choose;
use structs::corners::Corners;
use structs::field::Field;
use structs::list_field::ListField;
use structs::list_item::ListItem;
use structs::place::Place;
use structs::row_state::RowState;
use structs::secret_field::SecretField;
use structs::target::Target;

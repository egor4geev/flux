//! The sizes several drawing files share: the insets, the gaps, the text.

pub(in crate::ui::view) const ROW_INSET: f32 = 6.;

/// Around the words of a button that opens a menu and has no frame.
pub(in crate::ui::view) const MENU_PADDING: f32 = 8.;

pub(in crate::ui::view) const CHEVRON_WIDTH: f32 = 16.;

pub(in crate::ui::view) const CHEVRON_SIZE: f32 = 12.;

pub(in crate::ui::view) const TEXT_SIZE: f32 = 13.;

/// Text, fields and buttons line up with the title.
pub(in crate::ui::view) const CONTENT_INSET: f32 = ROW_INSET + 8.;

/// The gap between the cards of two-line rows in a Settings block.
pub(in crate::ui::view) const SETTINGS_ROW_GAP: f32 = 8.;

/// A dialog's content lines up with its title: the frame's padding less the elements' inset.
pub(in crate::ui::view) const DIALOG_PADDING: f32 = 20. - CONTENT_INSET;

/// The inset of a part from the edges of an island: a group, a choice, a side's rows.
pub(in crate::ui::view) const PART_INSET: f32 = 10.;

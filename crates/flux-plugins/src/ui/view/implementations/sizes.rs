//! The sizes several drawing files share: the insets, the gaps, the text.

pub(in crate::ui::view) const ROW_INSET: f32 = 6.;

pub(in crate::ui::view) const CHEVRON_WIDTH: f32 = 16.;

pub(in crate::ui::view) const CHEVRON_SIZE: f32 = 12.;

pub(in crate::ui::view) const TEXT_SIZE: f32 = 13.;

/// Text, fields and buttons line up with the title.
pub(in crate::ui::view) const CONTENT_INSET: f32 = ROW_INSET + 8.;

/// The gap between the cards of two-line rows in a Settings block.
pub(in crate::ui::view) const SETTINGS_ROW_GAP: f32 = 8.;

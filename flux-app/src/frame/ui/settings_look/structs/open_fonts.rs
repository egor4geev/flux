use gpui::{Entity, Subscription};

use crate::base::picker::Picker;
use crate::frame::ui::settings_look::{FontKind, FontList};

/// The list of fonts open under its button.
pub(in crate::frame::ui::settings_look) struct OpenFonts {
    pub(in crate::frame::ui::settings_look) kind: FontKind,
    pub(in crate::frame::ui::settings_look) list: Entity<Picker<FontList>>,
    pub(in crate::frame::ui::settings_look) _closed: Subscription,
}

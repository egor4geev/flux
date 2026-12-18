use gpui::SharedString;

use crate::base::theme::{Appearance, Theme};
use crate::welcome::ui::appearance::Source;

/// A card of the theme row.
pub(in crate::welcome::ui::appearance) struct Card {
    pub(in crate::welcome::ui::appearance) name: SharedString,
    pub(in crate::welcome::ui::appearance) appearance: Appearance,
    pub(in crate::welcome::ui::appearance) source: Source,
    /// Its colors; none for a catalog theme whose package hasn't been read.
    pub(in crate::welcome::ui::appearance) preview: Option<Theme>,
}

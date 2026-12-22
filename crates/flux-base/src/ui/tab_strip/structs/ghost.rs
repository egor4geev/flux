use gpui::EntityId;

use crate::motion;
use crate::ui::tab_strip::{Face, Place};

/// A closed tab fading out where it was.
pub(in crate::ui::tab_strip) struct Ghost {
    pub(in crate::ui::tab_strip) id: EntityId,
    pub(in crate::ui::tab_strip) place: Place,
    pub(in crate::ui::tab_strip) face: Face,
    pub(in crate::ui::tab_strip) leaving: motion::Leaving<()>,
}

use gpui::EntityId;

use crate::base::motion;
use crate::base::ui::tab_strip::{Face, Place};

/// A closed tab fading out where it was.
pub(in crate::base::ui::tab_strip) struct Ghost {
    pub(in crate::base::ui::tab_strip) id: EntityId,
    pub(in crate::base::ui::tab_strip) place: Place,
    pub(in crate::base::ui::tab_strip) face: Face,
    pub(in crate::base::ui::tab_strip) leaving: motion::Leaving<()>,
}

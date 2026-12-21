use crate::notification_center::NotificationId;
use crate::ui::notifications::{Shown, Slot};

impl Slot {
    /// The card on screen, not one on its way out.
    pub(in crate::ui::notifications) fn shown(&self) -> Option<&Shown> {
        match self {
            Slot::Shown(shown) => Some(shown),
            Slot::Leaving(_) => None,
        }
    }

    pub(in crate::ui::notifications) fn id(&self) -> NotificationId {
        match self {
            Slot::Shown(shown) => shown.id,
            Slot::Leaving(leaving) => leaving.value.id,
        }
    }
}

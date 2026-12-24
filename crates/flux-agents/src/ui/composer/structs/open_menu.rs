use gpui::{Bounds, Entity, Pixels, Subscription};

use crate::ui::composer::{Picker, PickerMenu};

/// A picker's open menu.
pub(in crate::ui::composer) struct OpenMenu {
    pub(in crate::ui::composer) picker: Picker,
    pub(in crate::ui::composer) menu: Entity<PickerMenu>,
    pub(in crate::ui::composer) anchor: Bounds<Pixels>,
    pub(in crate::ui::composer) _subscriptions: [Subscription; 3],
}

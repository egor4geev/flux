use crate::base::ui::notifications::Slot;

/// The cards of a window, newest at the bottom; the ones that have gone stay in their place until
/// their exit ends.
#[derive(Default)]
pub struct Notifications {
    pub(in crate::base::ui::notifications) slots: Vec<Slot>,
}

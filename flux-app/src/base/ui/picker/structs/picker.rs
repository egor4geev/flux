use gpui::{Entity, FocusHandle, Subscription, UniformListScrollHandle};

use crate::base::api::PickerDelegate;
use crate::base::input::TextInput;
use crate::base::ui::picker::ListHeight;

pub struct Picker<D: PickerDelegate> {
    pub delegate: D,
    pub(in crate::base::ui::picker) query: Entity<TextInput>,
    /// The keys' focus of a list without the query field.
    pub(in crate::base::ui::picker) focus: FocusHandle,
    pub(in crate::base::ui::picker) selected: usize,
    pub(in crate::base::ui::picker) scroll: UniformListScrollHandle,
    pub(in crate::base::ui::picker) height: ListHeight,
    pub(in crate::base::ui::picker) _subscription: Subscription,
}

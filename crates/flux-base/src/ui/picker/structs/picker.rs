use gpui::{Entity, FocusHandle, Subscription, UniformListScrollHandle};

use crate::api::PickerDelegate;
use crate::input::TextInput;
use crate::ui::picker::ListHeight;

pub struct Picker<D: PickerDelegate> {
    pub delegate: D,
    pub(in crate::ui::picker) query: Entity<TextInput>,
    /// The keys' focus of a list without the query field.
    pub(in crate::ui::picker) focus: FocusHandle,
    pub(in crate::ui::picker) selected: usize,
    pub(in crate::ui::picker) scroll: UniformListScrollHandle,
    pub(in crate::ui::picker) height: ListHeight,
    pub(in crate::ui::picker) _subscription: Subscription,
}

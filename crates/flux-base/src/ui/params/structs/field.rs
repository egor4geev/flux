use gpui::{FocusHandle, SharedString, Subscription, Task};

use crate::params::Param;
use crate::ui::params::FieldInput;

/// The state of a typed parameter's row (a text, a number, several lines), kept while the row is drawn.
pub(in crate::ui::params) struct Field {
    pub(in crate::ui::params) input: FieldInput,
    /// As it was drawn last: its value and how to save another.
    pub(in crate::ui::params) param: Param,
    /// Typed and not saved yet.
    pub(in crate::ui::params) dirty: bool,
    /// The value in the settings is on its way to what was typed here: the field keeps the text as it was
    /// typed ("*.md;*.txt") until the focus leaves it.
    pub(in crate::ui::params) own: bool,
    /// Why the text can't be saved.
    pub(in crate::ui::params) error: Option<SharedString>,
    /// Tab comes here and goes on to the input, which is no tab stop itself.
    pub(in crate::ui::params) stop: FocusHandle,
    /// Saves after a pause in typing.
    pub(in crate::ui::params) saving: Option<Task<()>>,
    pub(in crate::ui::params) _subscriptions: Vec<Subscription>,
}

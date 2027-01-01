use flux_dap::VariablePath;
use gpui::{Entity, FocusHandle, UniformListScrollHandle};

use crate::base::input::TextInput;
use crate::debug::ui::panel::EditedWatch;

/// The variables and the watches as the user looks at them.
pub(in crate::debug::ui::panel) struct ValueList {
    /// The row the keyboard is at: a step brings other values, the names stay.
    pub(in crate::debug::ui::panel) at: Option<VariablePath>,
    pub(in crate::debug::ui::panel) scroll: UniformListScrollHandle,
    pub(in crate::debug::ui::panel) focus: FocusHandle,
    pub(in crate::debug::ui::panel) add: Entity<TextInput>,
    pub(in crate::debug::ui::panel) edited: Option<EditedWatch>,
}

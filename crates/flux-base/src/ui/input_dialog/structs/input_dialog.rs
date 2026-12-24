use gpui::{App, Entity, FocusHandle, SharedString, Subscription, Window};

use crate::icons::IconName;
use crate::input::TextInput;

type Validate = Box<dyn Fn(&str, &[bool], &App) -> Result<(), SharedString>>;
type OnConfirm = Box<dyn FnOnce(String, Vec<bool>, &mut Window, &mut App)>;

pub struct InputDialog {
    pub(in crate::ui::input_dialog) icon: IconName,
    pub(in crate::ui::input_dialog) title: SharedString,
    /// What stands over the field: what the dialog works with, and the names in it that stand out.
    pub(in crate::ui::input_dialog) note: Option<(SharedString, Vec<SharedString>)>,
    pub(in crate::ui::input_dialog) label: SharedString,
    pub(in crate::ui::input_dialog) input: Entity<TextInput>,
    /// The dialog's own focus: its keys, and the way of Tab around its controls.
    pub(in crate::ui::input_dialog) focus: FocusHandle,
    pub(in crate::ui::input_dialog) checkboxes: Vec<(SharedString, bool)>,
    pub(in crate::ui::input_dialog) confirm_label: SharedString,
    pub(in crate::ui::input_dialog) validate: Option<Validate>,
    pub(in crate::ui::input_dialog) on_confirm: Option<OnConfirm>,
    pub(in crate::ui::input_dialog) error: Option<SharedString>,
    /// The error is shown from the first edit on: an empty field says nothing.
    pub(in crate::ui::input_dialog) edited: bool,
    pub(in crate::ui::input_dialog) _subscription: Subscription,
}

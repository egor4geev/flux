use gpui::{App, Entity, SharedString, Subscription, Window};

use crate::base::input::TextInput;

pub(in crate::base::ui::input_dialog) type Validate =
    Box<dyn Fn(&str, &[bool], &App) -> Result<(), SharedString>>;

pub(in crate::base::ui::input_dialog) type OnConfirm =
    Box<dyn FnOnce(String, Vec<bool>, &mut Window, &mut App)>;

pub struct InputDialog {
    pub(in crate::base::ui::input_dialog) title: SharedString,
    /// A line under the title: what the dialog is about ("from main").
    pub(in crate::base::ui::input_dialog) subtitle: Option<SharedString>,
    pub(in crate::base::ui::input_dialog) input: Entity<TextInput>,
    pub(in crate::base::ui::input_dialog) checkboxes: Vec<(SharedString, bool)>,
    pub(in crate::base::ui::input_dialog) confirm_label: SharedString,
    pub(in crate::base::ui::input_dialog) validate: Option<Validate>,
    pub(in crate::base::ui::input_dialog) on_confirm: Option<OnConfirm>,
    /// Why the text can't be taken now; shown once the user typed something.
    pub(in crate::base::ui::input_dialog) error: Option<SharedString>,
    pub(in crate::base::ui::input_dialog) edited: bool,
    pub(in crate::base::ui::input_dialog) _subscription: Subscription,
}

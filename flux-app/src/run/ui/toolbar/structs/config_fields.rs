use flux_run::RunKind;
use gpui::{Entity, Subscription};

use crate::base::input::TextInput;
use crate::run::ui::toolbar::structs::env_row_inputs::EnvRowInputs;

/// The form of [`RunConfigModal`](super::run_config_modal::RunConfigModal). Each configuration comes
/// with fields of its own: ⌘Z in them never brings the text of another one.
pub(in crate::run::ui::toolbar) struct ConfigFields {
    pub(in crate::run::ui::toolbar) name: Entity<TextInput>,
    pub(in crate::run::ui::toolbar) command: Entity<TextInput>,
    pub(in crate::run::ui::toolbar) cwd: Entity<TextInput>,
    pub(in crate::run::ui::toolbar) pre_launch: Entity<TextInput>,
    pub(in crate::run::ui::toolbar) env: Vec<EnvRowInputs>,
    pub(in crate::run::ui::toolbar) kind: RunKind,
    pub(in crate::run::ui::toolbar) _subscriptions: Vec<Subscription>,
}

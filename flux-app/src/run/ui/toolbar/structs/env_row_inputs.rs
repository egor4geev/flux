use gpui::Entity;

use crate::base::input::TextInput;

/// One `KEY = VALUE` environment variable row inside [`RunConfigModal`](super::run_config_modal::RunConfigModal).
pub(in crate::run::ui::toolbar) struct EnvRowInputs {
    pub(in crate::run::ui::toolbar) key: Entity<TextInput>,
    pub(in crate::run::ui::toolbar) value: Entity<TextInput>,
    /// Which variable of the configuration it was.
    pub(in crate::run::ui::toolbar) origin: Option<usize>,
}

use gpui::Entity;

use crate::base::input::TextInput;

/// One `KEY = VALUE` environment variable row inside [`RunConfigModal`](super::run_config_modal::RunConfigModal).
pub(in crate::run::ui::toolbar) struct EnvRowInputs {
    pub(in crate::run::ui::toolbar) key: Entity<TextInput>,
    pub(in crate::run::ui::toolbar) value: Entity<TextInput>,
    /// Original raw value (may contain `\t` or `\n` before single-line input normalization).
    pub(in crate::run::ui::toolbar) orig_value_raw: String,
    /// Normalized value shown in `TextInput` immediately after `set_text`.
    pub(in crate::run::ui::toolbar) orig_value_shown: String,
}

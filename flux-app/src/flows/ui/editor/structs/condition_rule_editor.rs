use flux_flow::Condition;
use gpui::{Entity, Subscription};

use crate::base::input::TextInput;
use crate::flows::ui::editor::ConditionOpChoice;

/// One editable leaf rule inside the Guard condition editor.
pub(in crate::flows::ui) struct ConditionRuleEditor {
    pub field_input: Entity<TextInput>,
    pub op: ConditionOpChoice,
    pub value_input: Entity<TextInput>,
    /// Original parsed leaf condition & normalized initial texts so editing unrelated Guard fields
    /// (like cooldown) never alters string-vs-number JSON types on untouched rules.
    pub(in crate::flows::ui::editor) original: Option<Condition>,
    pub(in crate::flows::ui::editor) initial_field: String,
    pub(in crate::flows::ui::editor) initial_op: ConditionOpChoice,
    pub(in crate::flows::ui::editor) initial_value: String,
    pub(in crate::flows::ui::editor) _subs: Vec<Subscription>,
}

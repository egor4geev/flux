use crate::SelectOption;

/// The kind and default value of an agent-specific setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingKind {
    Bool {
        default: bool,
    },
    Text {
        default: String,
        placeholder: Option<String>,
    },
    Select {
        default: String,
        options: Vec<SelectOption>,
    },
    StringList {
        default: Vec<String>,
        placeholder: Option<String>,
    },
}

use crate::api::{ChoiceOption, RecordField};

#[derive(Debug, Clone, PartialEq)]
pub enum SettingKind {
    /// A switch.
    Bool,
    /// A text field.
    String,
    /// A number field.
    Integer { min: Option<i64>, max: Option<i64> },
    /// One of the options.
    Choice(Vec<ChoiceOption>),
    /// A list of strings, a row each.
    StringList,
    /// A token or a password (API 0.3): a masked field whose value Flux keeps encrypted — the
    /// plugin's secret named by the setting's key (`secrets.get`) — never in `settings.json`. No
    /// default.
    Secret,
    /// A button (API 0.3) that runs one of the plugin's commands, with `argument` in the
    /// command's context: "Sign In…", "Check Connection". It has no value.
    Button {
        command: String,
        argument: Option<String>,
    },
    /// A line the plugin writes (API 0.3, `settings.set-status`): "Signed in as …". The default
    /// is its text until the plugin writes one. It has no value.
    Status,
    /// A heading (API 0.3) that starts a group of the settings below it, with the description
    /// under it. It has no value.
    Section,
    /// Several lines of text (API 0.3): a prompt, a template.
    Text,
    /// A list of records with the same fields (API 0.3), a card each, added, removed and moved by
    /// the user: the plugin's own actions (a name, a prompt, a mode). The value is a list of
    /// objects by the fields' keys; a missing key — the field's default.
    Records(Vec<RecordField>),
}

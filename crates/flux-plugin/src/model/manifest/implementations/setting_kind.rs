use crate::model::manifest::SettingKind;

impl SettingKind {
    /// The setting has a value in `settings.json` (`settings.get`, `settings.set`): not a secret,
    /// a button, a status or a section.
    pub fn has_value(&self) -> bool {
        matches!(
            self,
            SettingKind::Bool
                | SettingKind::String
                | SettingKind::Integer { .. }
                | SettingKind::Choice(_)
                | SettingKind::StringList
                | SettingKind::Text
                | SettingKind::Records(_)
        )
    }
}

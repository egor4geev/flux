use crate::base::api::Appearance;

/// A theme file read, not yet applied to a base.
pub(in crate::base::model::theme) struct ThemeFile {
    pub(in crate::base::model::theme) name: String,
    pub(in crate::base::model::theme) appearance: Appearance,
    pub(in crate::base::model::theme) ui: toml::Table,
    pub(in crate::base::model::theme) syntax: toml::Table,
    pub(in crate::base::model::theme) terminal: toml::Table,
}

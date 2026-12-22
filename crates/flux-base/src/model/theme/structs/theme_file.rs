use crate::api::Appearance;

/// A theme file read, not yet applied to a base.
pub(in crate::model::theme) struct ThemeFile {
    pub(in crate::model::theme) name: String,
    pub(in crate::model::theme) appearance: Appearance,
    pub(in crate::model::theme) ui: toml::Table,
    pub(in crate::model::theme) syntax: toml::Table,
    pub(in crate::model::theme) terminal: toml::Table,
}

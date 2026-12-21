use crate::RunCommand;

#[derive(Debug, Clone, PartialEq)]
pub(in crate::model::menus) struct Item {
    /// The command's title in the interface language.
    pub(in crate::model::menus) label: String,
    pub(in crate::model::menus) action: RunCommand,
}

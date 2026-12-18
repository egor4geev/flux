use crate::plugins::RunCommand;

#[derive(Debug, Clone, PartialEq)]
pub(in crate::plugins::model::menus) struct Item {
    /// The command's title in the interface language.
    pub(in crate::plugins::model::menus) label: String,
    pub(in crate::plugins::model::menus) action: RunCommand,
}

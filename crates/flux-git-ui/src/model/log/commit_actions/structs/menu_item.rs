use crate::model::log::commit_actions::CommitAction;

/// An entry of the menu of the chosen commits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MenuItem {
    pub(crate) action: CommitAction,
    pub(crate) enabled: bool,
    /// A line stands over it.
    pub(crate) starts_group: bool,
}

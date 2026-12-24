/// What the menu depends on.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::frame::model::editor_menu) struct Facts {
    pub(in crate::frame::model::editor_menu) selection: bool,
    pub(in crate::frame::model::editor_menu) read_only: bool,
    /// A field without a file: a commit message.
    pub(in crate::frame::model::editor_menu) message: bool,
    pub(in crate::frame::model::editor_menu) file: bool,
    pub(in crate::frame::model::editor_menu) claude: bool,
    /// Default enabled agent descriptor; `None` shows "Connect an agent…".
    pub(in crate::frame::model::editor_menu) default_agent: Option<flux_agent::AgentDescriptor>,
    /// Other enabled agents offered at the bottom of the submenu.
    pub(in crate::frame::model::editor_menu) other_agents: Vec<flux_agent::AgentDescriptor>,
    /// Problems in the selection or on the caret's line: Fix with agent.
    pub(in crate::frame::model::editor_menu) problems: bool,
    /// Back and Forward lead somewhere.
    pub(in crate::frame::model::editor_menu) ways: (bool, bool),
    /// The file is in a repository, with a version in HEAD.
    pub(in crate::frame::model::editor_menu) tracked: bool,
    /// A change against HEAD on the caret's line: Rollback Lines.
    pub(in crate::frame::model::editor_menu) change_at_caret: bool,
    /// Soft-Wrap's state, where it applies (part 10.5): not in a commit message, a diff, read-only
    /// text.
    pub(in crate::frame::model::editor_menu) soft_wrap: Option<bool>,
}

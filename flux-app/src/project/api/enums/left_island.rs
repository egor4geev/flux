//! The saved choice of tool on the left.

/// What the left island shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LeftIsland {
    #[default]
    Tree,
    Commit,
    /// The Claude console (part «Пульт Claude»).
    Claude,
    /// A plugin's window (`location = "left"`, API 0.5): [`ProjectState::left_plugin`](crate::project::api::ProjectState::left_plugin).
    Plugin,
    Hidden,
}

/// A launchpad tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// Project tree: an island on the left.
    Project,
    /// The commit window: the left island, in place of the tree.
    Commit,
    /// Project search: the "Find in Files" window over the islands.
    FindInFiles,
    /// Terminals: an island under the editor.
    Terminal,
    /// The Git window (the log): the island under the editor, in place of the terminals.
    Git,
    /// The Claude console: the left island, in place of the tree (part «Пульт Claude»).
    Claude,
    /// Full-content Automations workspace (ADR-045, ⇧⌘2).
    Flows,
    /// The Notifications window: the island on the right. At the bottom of the strip, apart from
    /// the tools of the left and the bottom.
    Notifications,
}

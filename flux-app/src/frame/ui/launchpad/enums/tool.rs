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
    /// The Problems panel: the island under the editor, over the Git window and the terminals.
    Problems,
    /// The run panel: the island under the editor, over the Git window and the terminals.
    Run,
    /// The debug panel: the same island, over the run panel.
    Debug,
    /// The agents console: the left island, in place of the tree.
    Agents,
    /// Full-content Automations workspace (ADR-045, ⇧⌘2).
    Flows,
    Boards,
    /// The notifications: a popup at the bell of the status bar.
    Notifications,
    /// The settings; the gear of the title bar opens them too.
    Settings,
}

/// How tall the rows are (Settings → Appearance → Interface): lists, the tree, the code, the tabs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Density {
    /// Native's own: room around every row.
    #[default]
    Spacious,
    /// Shorter rows and smaller code: more fits on the screen.
    Compact,
}

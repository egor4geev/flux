/// Whose problems the panel lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ProblemScope {
    #[default]
    Project,
    /// The file of the active tab.
    File,
}

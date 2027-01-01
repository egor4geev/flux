/// One of the configurations in the window that edits them, by its place in its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum EditingTarget {
    /// Saved in `.flux/run.toml`.
    SavedProject(usize),
    /// Found in the project; saving its changes puts a copy into the file.
    AutoCopy(usize),
    /// Not in the file yet: made by “New configuration”, or what a mark in the code runs.
    NewDraft(usize),
}

/// How reading the files of the selected stash went; the files are in the list under the stashes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StashFiles {
    Loading,
    Ready,
    Failed(String),
}

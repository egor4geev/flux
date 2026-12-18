/// Local changes in the way of an operation, from git's error: files whose changes would be
/// overwritten (`local`), untracked files that would be overwritten (`untracked`), or a rebase
/// that needs a clean working tree (`dirty`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Blocked {
    pub local: Vec<String>,
    pub untracked: Vec<String>,
    pub dirty: bool,
}

/// Why a rebase waits with nothing to resolve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pause {
    /// At an `edit`: the commit is there to be changed.
    Edit,
    /// The commits joined into one undo each other: nothing is left for it.
    Emptied,
}

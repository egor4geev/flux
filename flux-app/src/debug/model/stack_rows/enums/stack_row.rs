/// A row of the list; a thread and a call go by their places in what the rows were made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StackRow {
    Thread(usize),
    Call {
        thread: usize,
        call: usize,
    },
    /// Calls of libraries one after another, as one row.
    Libraries {
        thread: usize,
        from: usize,
        count: usize,
    },
    /// The next calls can be asked for.
    More(usize),
}

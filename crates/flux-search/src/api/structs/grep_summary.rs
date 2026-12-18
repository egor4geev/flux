/// Search summary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GrepSummary {
    /// How many files were scanned (including binary ones).
    pub files_searched: usize,
    /// How many files contained matches.
    pub files_matched: usize,
    /// How many matches were returned (at most [`GrepOptions::max_matches`](crate::GrepOptions::max_matches)).
    pub matches: usize,
    /// Stopped at [`GrepOptions::max_matches`](crate::GrepOptions::max_matches).
    pub truncated: bool,
    /// Stopped because of the cancellation flag.
    pub cancelled: bool,
}

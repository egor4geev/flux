use crate::ApprovedGet;

/// What the host has to do next for a page's queue.
pub enum RequestStep {
    /// Show the question about the current request.
    Ask,
    /// Load the address, then report `token` as finished.
    Load { token: u64, get: ApprovedGet },
    /// Answer this page id with nothing: the page is over a limit.
    Refuse(u32),
}

/// Non-secret diagnostic reason explaining why a board's network request did not succeed or prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkIssue {
    PolicyBlocked,
    InvalidUrl,
    TooManyRequests,
    FetchFailed,
}

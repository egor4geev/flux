/// One pending HTTPS GET request awaiting a single-step user decision inside the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingNetworkRequest {
    pub token: u64,
    pub host: String,
    pub safe_url: String,
    pub full_url: String,
    pub has_hidden_query: bool,
    pub allow_ready: bool,
}

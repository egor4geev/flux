/// Safe, secret-free display of a persisted exact-URL grant for revocation inside the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkGrantSummary {
    pub id: String,
    pub host: String,
    pub safe_label: String,
}

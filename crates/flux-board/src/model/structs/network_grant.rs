use serde::{Deserialize, Serialize};

/// Exact-URL grant bound to one board identity and HTML content hash without storing raw URLs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkGrant {
    pub id: String,
    pub host: String,
    pub safe_label: String,
    pub salt: String,
    pub url_digest: String,
}

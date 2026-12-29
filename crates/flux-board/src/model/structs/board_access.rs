use crate::NetworkGrant;

/// Owned by one document instance. Holds salted exact-URL fingerprints, never raw granted URLs.
#[derive(Default)]
pub struct BoardAccess {
    pub(in crate::model) scope_key: String,
    pub(in crate::model) content_hash: String,
    pub(in crate::model) grants: Vec<NetworkGrant>,
    pub(in crate::model) pending: Option<(u64, String)>,
}

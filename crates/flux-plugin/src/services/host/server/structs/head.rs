/// A request's head.
pub(in crate::services::host::server) struct Head {
    pub(in crate::services::host::server) method: String,
    /// The path with the query.
    pub(in crate::services::host::server) target: String,
    /// HTTP/1.1 (true) or 1.0.
    pub(in crate::services::host::server) http11: bool,
    /// Names in lowercase.
    pub(in crate::services::host::server) headers: Vec<(String, String)>,
}

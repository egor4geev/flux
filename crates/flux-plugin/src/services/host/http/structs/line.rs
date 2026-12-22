/// The plugin's log line about a request: what was asked for (the URL without its query), then
/// what came of it.
pub(in crate::services::host::http) struct Line {
    pub(in crate::services::host::http) method: String,
    pub(in crate::services::host::http) url: String,
    /// Where `FLUX_PLUGIN_HTTP_OVERRIDE` sends it instead: the replacement.
    pub(in crate::services::host::http) via: Option<String>,
}

use std::time::Duration;

use ureq::http::{HeaderName, HeaderValue, Method};
use url::Url;

/// A request checked and ready: the URL is http or https, to a host the manifest allows, the
/// method and the headers are valid.
pub(in crate::services::host::http) struct Prepared {
    pub(in crate::services::host::http) method: Method,
    pub(in crate::services::host::http) url: Url,
    pub(in crate::services::host::http) headers: Vec<(HeaderName, HeaderValue)>,
    pub(in crate::services::host::http) body: Option<Vec<u8>>,
    pub(in crate::services::host::http) timeout: Duration,
    pub(in crate::services::host::http) follow: bool,
}

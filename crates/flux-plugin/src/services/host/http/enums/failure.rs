use crate::api::bindings::flux::plugin::http;

/// Why a call failed before an [`http::HttpError`] is made of it (the cancel flag decides first).
pub(in crate::services::host::http) enum Failure {
    Ureq(ureq::Error),
    Io(std::io::Error),
    Api(http::HttpError),
}

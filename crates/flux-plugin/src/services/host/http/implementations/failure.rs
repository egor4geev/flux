use crate::api::bindings::flux::plugin::http;
use crate::services::host::http::Failure;

impl From<http::HttpError> for Failure {
    fn from(err: http::HttpError) -> Self {
        Failure::Api(err)
    }
}

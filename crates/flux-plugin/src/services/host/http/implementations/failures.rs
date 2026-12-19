//! A failed request as the WIT's error.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::api::bindings::flux::plugin::http;
use crate::services::host::http::Failure;

pub(in crate::services::host::http) fn failure(
    failure: Failure,
    cancel: &AtomicBool,
) -> http::HttpError {
    if cancel.load(Ordering::Relaxed) {
        return http::HttpError::Cancelled;
    }
    match failure {
        Failure::Api(err) => err,
        Failure::Ureq(ureq::Error::Timeout(_)) => http::HttpError::TimedOut,
        Failure::Ureq(ureq::Error::BodyExceedsLimit(_)) => http::HttpError::TooLarge,
        Failure::Ureq(ureq::Error::BadUri(err)) => http::HttpError::Invalid(err),
        Failure::Ureq(ureq::Error::Http(err)) => http::HttpError::Invalid(err.to_string()),
        Failure::Ureq(ureq::Error::HostNotFound) => {
            http::HttpError::Connection("The host isn't found".into())
        }
        Failure::Ureq(ureq::Error::Io(err)) | Failure::Io(err) => io_failure(err),
        Failure::Ureq(err) => http::HttpError::Connection(err.to_string()),
    }
}

fn io_failure(err: std::io::Error) -> http::HttpError {
    // The body reader wraps ureq's own errors into io errors.
    let err = match err.downcast::<ureq::Error>() {
        Ok(ureq::Error::Timeout(_)) => return http::HttpError::TimedOut,
        Ok(ureq::Error::BodyExceedsLimit(_)) => return http::HttpError::TooLarge,
        Ok(err) => return http::HttpError::Connection(err.to_string()),
        Err(err) => err,
    };
    match err.kind() {
        std::io::ErrorKind::TimedOut => http::HttpError::TimedOut,
        _ => http::HttpError::Connection(err.to_string()),
    }
}

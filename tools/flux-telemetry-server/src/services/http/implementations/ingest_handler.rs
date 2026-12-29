use std::io::Read;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::header::{CONTENT_ENCODING, CONTENT_TYPE, RETRY_AFTER};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::Utc;
use flate2::read::MultiGzDecoder;

use crate::api::{EventBatch, IngestResponse};
use crate::model::validation::validate_batch;
use crate::services::storage::IngestOutcome;

use super::super::structs::app_state::AppState;
use super::super::structs::error_response::ErrorResponse;

/// Maximum compressed request body size accepted by `POST /v1/events` (64 KiB).
pub(in crate::services::http) const MAX_COMPRESSED_BYTES: usize = 64 * 1024;

/// Maximum decompressed JSON body size to defend against gzip bombs (256 KiB).
pub(super) const MAX_DECOMPRESSED_BYTES: usize = 256 * 1024;

/// Handles `POST /v1/events` with strict gzip, size, schema, and dedup enforcement.
///
/// Never logs client IP addresses, headers, or request bodies.
pub(in crate::services::http) async fn post_events(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !state.rate_limiter.allow_global() {
        return too_many_requests();
    }

    if let Err(resp) = verify_ingest_headers(&headers) {
        return resp;
    }

    let gzip = headers.contains_key(CONTENT_ENCODING);
    if gzip && body.len() > MAX_COMPRESSED_BYTES {
        return error_json(
            StatusCode::PAYLOAD_TOO_LARGE,
            "compressed payload too large",
        );
    }

    let decompressed = if !gzip {
        body.to_vec()
    } else {
        match decompress_gzip_bounded(&body) {
            Ok(bytes) => bytes,
            Err(resp) => return resp,
        }
    };

    let raw_batch: EventBatch = match serde_json::from_slice(&decompressed) {
        Ok(batch) => batch,
        Err(_) => {
            return error_json(
                StatusCode::BAD_REQUEST,
                "invalid json payload or disallowed field",
            );
        }
    };

    let now = Utc::now().timestamp();
    let validated = match validate_batch(raw_batch, now) {
        Ok(batch) => batch,
        Err(err) => return error_json(StatusCode::BAD_REQUEST, &err.to_string()),
    };

    if !state.rate_limiter.allow_install(&validated.install_id) {
        return too_many_requests();
    }

    let store = state.store.clone();
    let result = tokio::task::spawn_blocking(move || store.ingest_batch(&validated, now)).await;

    match result {
        Ok(Ok(IngestOutcome::Accepted(accepted))) => (
            StatusCode::ACCEPTED,
            Json(IngestResponse {
                status: "accepted".to_string(),
                accepted,
            }),
        )
            .into_response(),
        Ok(Ok(IngestOutcome::Duplicate)) => (
            StatusCode::OK,
            Json(IngestResponse {
                status: "duplicate".to_string(),
                accepted: 0,
            }),
        )
            .into_response(),
        Ok(Err(err)) => {
            tracing::error!("storage ingest failure: {err}");
            error_json(StatusCode::INTERNAL_SERVER_ERROR, "storage error")
        }
        Err(_) => {
            tracing::error!("storage worker task aborted");
            error_json(StatusCode::INTERNAL_SERVER_ERROR, "internal error")
        }
    }
}

fn verify_ingest_headers(headers: &HeaderMap) -> Result<(), Response> {
    let encoding_ok = headers
        .get(CONTENT_ENCODING)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().eq_ignore_ascii_case("gzip"))
        .unwrap_or(false);
    if headers.contains_key(CONTENT_ENCODING) && !encoding_ok {
        return Err(error_json(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Content-Encoding must be gzip",
        ));
    }

    let content_type_ok = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(';').next())
        .map(|mime| mime.trim().eq_ignore_ascii_case("application/json"))
        .unwrap_or(false);
    if !content_type_ok {
        return Err(error_json(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Content-Type must be application/json",
        ));
    }

    Ok(())
}

fn decompress_gzip_bounded(compressed: &[u8]) -> Result<Vec<u8>, Response> {
    let decoder = MultiGzDecoder::new(compressed);
    let mut limited = decoder.take((MAX_DECOMPRESSED_BYTES + 1) as u64);
    let mut out = Vec::new();
    if limited.read_to_end(&mut out).is_err() {
        return Err(error_json(StatusCode::BAD_REQUEST, "invalid gzip payload"));
    }
    if out.len() > MAX_DECOMPRESSED_BYTES {
        return Err(error_json(
            StatusCode::PAYLOAD_TOO_LARGE,
            "decompressed payload too large",
        ));
    }
    Ok(out)
}

fn too_many_requests() -> Response {
    let mut resp = error_json(StatusCode::TOO_MANY_REQUESTS, "rate limit exceeded");
    resp.headers_mut()
        .insert(RETRY_AFTER, HeaderValue::from_static("1"));
    resp
}

fn error_json(status: StatusCode, message: &str) -> Response {
    (
        status,
        Json(ErrorResponse {
            error: message.to_string(),
        }),
    )
        .into_response()
}

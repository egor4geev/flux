use axum::extract::{Request, State};
use axum::http::header::{AUTHORIZATION, WWW_AUTHENTICATE};
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use subtle::ConstantTimeEq;

use super::super::structs::app_state::AppState;
use super::super::structs::error_response::ErrorResponse;

/// Enforces constant-time `Authorization: Bearer <token>` authentication on `/v1/stats/*`.
pub(in crate::services::http) async fn require_bearer_auth(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let authorized = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|raw| raw.strip_prefix("Bearer "))
        .map(|provided| {
            !state.stats_token.is_empty()
                && bool::from(provided.as_bytes().ct_eq(state.stats_token.as_bytes()))
        })
        .unwrap_or(false);

    if !authorized {
        let mut response = (
            StatusCode::UNAUTHORIZED,
            Json(ErrorResponse {
                error: "unauthorized".to_string(),
            }),
        )
            .into_response();
        response.headers_mut().insert(
            WWW_AUTHENTICATE,
            HeaderValue::from_static("Bearer realm=\"flux-telemetry-stats\""),
        );
        return response;
    }

    next.run(request).await
}

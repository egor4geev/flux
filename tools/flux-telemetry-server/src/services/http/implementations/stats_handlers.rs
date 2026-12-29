use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::Utc;

use crate::api::HealthResponse;

use super::super::structs::app_state::AppState;
use super::super::structs::days_query::DaysQuery;
use super::super::structs::error_response::ErrorResponse;
use super::super::structs::weeks_query::WeeksQuery;

const DEFAULT_DAYS: u32 = 14;
const MAX_DAYS: u32 = 365;
const DEFAULT_WEEKS: u32 = 8;
const MAX_WEEKS: u32 = 52;

/// Handles `GET /health`.
pub(in crate::services::http) async fn get_health(State(state): State<AppState>) -> Response {
    let store = state.store.clone();
    match tokio::task::spawn_blocking(move || store.health_check()).await {
        Ok(Ok(())) => (
            StatusCode::OK,
            Json(HealthResponse {
                status: "ok".to_string(),
                db: "ok".to_string(),
            }),
        )
            .into_response(),
        _ => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(HealthResponse {
                status: "error".to_string(),
                db: "unavailable".to_string(),
            }),
        )
            .into_response(),
    }
}

/// Handles `GET /v1/stats/overview?days=14`.
pub(in crate::services::http) async fn get_overview(
    State(state): State<AppState>,
    Query(query): Query<DaysQuery>,
) -> Response {
    let days = query.days.unwrap_or(DEFAULT_DAYS);
    if days == 0 || days > MAX_DAYS {
        return bad_query("days must be between 1 and 365");
    }

    let as_of = Utc::now().date_naive();
    let store = state.store.clone();
    match tokio::task::spawn_blocking(move || store.overview(days, as_of)).await {
        Ok(Ok(payload)) => (StatusCode::OK, Json(payload)).into_response(),
        Ok(Err(err)) => {
            tracing::error!("overview query error: {err}");
            storage_error()
        }
        Err(_) => storage_error(),
    }
}

/// Handles `GET /v1/stats/features?days=14`.
pub(in crate::services::http) async fn get_features(
    State(state): State<AppState>,
    Query(query): Query<DaysQuery>,
) -> Response {
    let days = query.days.unwrap_or(DEFAULT_DAYS);
    if days == 0 || days > MAX_DAYS {
        return bad_query("days must be between 1 and 365");
    }

    let as_of = Utc::now().date_naive();
    let store = state.store.clone();
    match tokio::task::spawn_blocking(move || store.features(days, as_of)).await {
        Ok(Ok(payload)) => (StatusCode::OK, Json(payload)).into_response(),
        Ok(Err(err)) => {
            tracing::error!("features query error: {err}");
            storage_error()
        }
        Err(_) => storage_error(),
    }
}

/// Handles `GET /v1/stats/retention?weeks=8`.
pub(in crate::services::http) async fn get_retention(
    State(state): State<AppState>,
    Query(query): Query<WeeksQuery>,
) -> Response {
    let weeks = query.weeks.unwrap_or(DEFAULT_WEEKS);
    if weeks == 0 || weeks > MAX_WEEKS {
        return bad_query("weeks must be between 1 and 52");
    }

    let as_of = Utc::now().date_naive();
    let store = state.store.clone();
    match tokio::task::spawn_blocking(move || store.retention(weeks, as_of)).await {
        Ok(Ok(payload)) => (StatusCode::OK, Json(payload)).into_response(),
        Ok(Err(err)) => {
            tracing::error!("retention query error: {err}");
            storage_error()
        }
        Err(_) => storage_error(),
    }
}

/// Returns `404 Not Found` for unknown subpaths inside `/v1/stats` after auth succeeds.
pub(in crate::services::http) async fn stats_not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorResponse {
            error: "not found".to_string(),
        }),
    )
        .into_response()
}

fn bad_query(message: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse {
            error: message.to_string(),
        }),
    )
        .into_response()
}

fn storage_error() -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ErrorResponse {
            error: "storage error".to_string(),
        }),
    )
        .into_response()
}

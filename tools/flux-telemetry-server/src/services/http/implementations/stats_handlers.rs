use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::Utc;

use crate::api::HealthResponse;

use super::super::structs::app_state::AppState;
use super::super::structs::error_response::ErrorResponse;
use crate::api::StatsQuery;
use axum::extract::Path;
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

pub(super) async fn stats(
    State(state): State<AppState>,
    Path(report): Path<String>,
    Query(q): Query<StatsQuery>,
) -> Response {
    if !matches!(
        report.as_str(),
        "overview" | "funnel" | "features" | "system" | "installs" | "retention"
    ) {
        return stats_not_found().await;
    }
    if !matches!(q.channel.as_deref(), None | Some("stable" | "beta" | "all"))
        || !matches!(
            q.exclude_internal.as_deref(),
            None | Some("true" | "false" | "1" | "0")
        )
        || !matches!(q.days, None | Some(1..=365))
        || !matches!(q.weeks, None | Some(1..=52))
        || !matches!(q.limit, None | Some(1..=500))
    {
        return bad_query("invalid stats filter");
    }
    match tokio::task::spawn_blocking(move || {
        state.store.stats(&report, q, Utc::now().date_naive())
    })
    .await
    {
        Ok(Ok(payload)) => Json(payload).into_response(),
        _ => storage_error(),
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

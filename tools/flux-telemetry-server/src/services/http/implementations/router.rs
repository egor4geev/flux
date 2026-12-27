use axum::extract::DefaultBodyLimit;
use axum::middleware;
use axum::routing::{get, post};
use axum::Router;

use super::super::structs::app_state::AppState;
use super::{auth, ingest_handler, stats_handlers};

/// Builds the complete axum HTTP router with auth on all `/v1/stats` routes.
pub fn build_router(state: AppState) -> Router {
    let stats_routes = Router::new()
        .route("/overview", get(stats_handlers::get_overview))
        .route("/features", get(stats_handlers::get_features))
        .route("/retention", get(stats_handlers::get_retention))
        .fallback(stats_handlers::stats_not_found)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_bearer_auth,
        ));

    Router::new()
        .route("/health", get(stats_handlers::get_health))
        .route(
            "/v1/events",
            post(ingest_handler::post_events)
                .layer(DefaultBodyLimit::max(ingest_handler::MAX_COMPRESSED_BYTES)),
        )
        .nest("/v1/stats", stats_routes)
        .with_state(state)
}

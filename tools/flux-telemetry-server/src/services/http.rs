//! Axum HTTP router, Bearer authentication, and endpoint handlers.

mod structs {
    pub(super) mod app_state;

    pub(super) mod error_response;
}

mod implementations {
    mod auth;
    mod ingest_handler;
    pub(super) mod router;
    mod stats_handlers;

    #[cfg(test)]
    mod http_tests;
}

pub use implementations::router::build_router;
pub use structs::app_state::AppState;

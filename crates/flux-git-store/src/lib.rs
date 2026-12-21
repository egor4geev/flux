//! Per-window Git model. The editor supplies document access, and the window handles the actions.
pub mod actions;
pub mod api;
mod model {
    pub mod store;
}
mod services {
    pub(crate) mod repo_jobs;
}
pub use api::{GitDocument, GitEvent};
pub use model::store::*;

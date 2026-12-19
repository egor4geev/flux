use serde::{Deserialize, Serialize};

use crate::api::implementations::defaults::{default_agent_timeout_secs, default_true};

/// Built-in Flux core operation node (worktree, project check command, notification, etc.).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum FluxOpConfig {
    /// Runs a project command (e.g. `cargo check`, `cargo test`) to verify "0 new errors".
    ProjectCheck {
        command: String,
        #[serde(default = "default_agent_timeout_secs")]
        timeout_secs: u64,
    },
    /// Prepares or cleans up an isolated git worktree (wired to `flux-git` in Part 4).
    GitWorktree {
        branch_template: String,
        #[serde(default = "default_true")]
        cleanup_on_finish: bool,
    },
    /// Posts a notification into Flux's notification center (and optionally `flux.remote`).
    Notify {
        title_template: String,
        body_template: String,
        #[serde(default)]
        also_remote: bool,
    },
    /// Resolves a project from the flow's [`FlowScope::ProjectGroup`] and stores it in context.
    ///
    /// [`FlowScope::ProjectGroup`]: crate::FlowScope::ProjectGroup
    RouteProjectGroup,
}

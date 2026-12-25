//! Built-in Part 2 automation templates and synthetic dry-run event builders (ADR-045).
//!
//! Every template creates a valid, acyclic [`Flow`] with safe defaults:
//! - Disabled on creation until the user configures and enables it.
//! - `SandboxProfile::ReadOnly` (Part 2 scope).
//! - `ApprovalMode::RequireApproval` by default (never autonomous without explicit confirmation).
//! - `filter_self = true` anti-loop protection and per-target cooldown / streak limits.
//! - Clean layout coordinates ready for the Part 3 visual canvas.
//!
//! [`Flow`]: flux_flow::Flow

/// The enums, one per file.
mod enums {
    pub(super) mod template_kind;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod creation;
    pub(super) mod events;
    mod template_kind;
}

pub use enums::template_kind::TemplateKind;
pub(crate) use implementations::creation::{
    copy_flow, create_blank_flow, create_template_flow, default_candidates, unique_flow_id,
};
pub(crate) use implementations::events::{synthetic_event_for_flow, trigger_choices_for_plugin};

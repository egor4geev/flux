//! Foreign-text taint tracking and sandbox enforcement (ADR-045).
//!
//! Security boundaries are enforced by Flux code — never by prompts:
//! 1. Any run triggered by [`EventSource::OtherPerson`] is permanently marked
//!    `tainted_by_foreign_text = true`.
//! 2. Full autonomy with code modification and `git push` is allowed **only** for the user's own
//!    tasks (`!tainted`). A tainted run can never perform an autonomous `git push`, and protected
//!    branches (`main`, `master`, `pre-release`, …) are always blocked from autonomous push.
//! 3. If a tainted run edits code (`did_write_code`), **every** outbound write action — both
//!    `PluginAction` nodes and `write = true` plugin tools invoked directly by the agent — MUST
//!    go through human approval, regardless of node `FullAutonomy` or `plugins.confirm_tools = false`.
//! 4. If a tainted run is strictly read-only (`!did_write_code`) and the user explicitly enabled
//!    `FullAutonomy` on the flow and action, an autonomous outbound reply is allowed **only** to
//!    the triggering event's own chat or task (`target == origin_target`). Any other target (or
//!    unknown target) is forced through human approval.
//!
//! [`EventSource::OtherPerson`]: crate::EventSource::OtherPerson

/// The enums, one per file.
mod enums {
    pub(super) mod approval_decision;
    pub(super) mod approval_reason;
}
/// The structs, one per file.
mod structs {
    pub(super) mod approved_draft_grant;
    pub(super) mod effective_agent_policy;
    pub(super) mod run_security_context;
}
/// The code: the methods of the types above (named as their files), the agent's sandbox policy and
/// the approval of outbound writes.
mod implementations {
    pub(super) mod agent_policy;
    mod approval_reason;
    pub(super) mod outbound_writes;
    mod run_security_context;
}

pub use enums::approval_decision::ApprovalDecision;
pub use enums::approval_reason::ApprovalReason;
pub use implementations::agent_policy::{effective_agent_policy, is_git_push_allowed};
pub use implementations::outbound_writes::{
    evaluate_agent_write_tool_call, evaluate_outbound_write, resolve_verified_action_target,
};
pub use structs::approved_draft_grant::ApprovedDraftGrant;
pub use structs::effective_agent_policy::EffectiveAgentPolicy;
pub use structs::run_security_context::RunSecurityContext;

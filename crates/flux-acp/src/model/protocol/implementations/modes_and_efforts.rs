//! The roles of mode IDs, the Bypass mode and Gemini's default modes and efforts.

use flux_agent::{EffortOption, ModeOption, ModeRole};

pub fn mode_role_from_id(id: &str) -> ModeRole {
    match id {
        "default" => ModeRole::Default,
        "accept-edits" | "acceptEdits" => ModeRole::AcceptEdits,
        "plan" => ModeRole::Plan,
        "auto" => ModeRole::Auto,
        "dontAsk" | "dont-ask" => ModeRole::DontAsk,
        "bypassPermissions" | "bypass-permissions" | "yolo" => ModeRole::BypassPermissions,
        _ => ModeRole::Custom,
    }
}

/// Mode identifier for full autopilot (passes `--dangerously-skip-permissions` on launch and
/// auto-approves `session/request_permission` when toggled live).
pub const BYPASS_PERMISSIONS_MODE_ID: &str = "bypass-permissions";

pub fn bypass_permissions_mode() -> ModeOption {
    ModeOption {
        id: BYPASS_PERMISSIONS_MODE_ID.into(),
        name: "Bypass permissions".into(),
        description: "Approve edits and commands automatically without asking.".into(),
        role: ModeRole::BypassPermissions,
    }
}

/// Default permission modes advertised by `agy acp` before a session starts.
pub fn gemini_default_modes() -> Vec<ModeOption> {
    vec![
        ModeOption {
            id: "default".into(),
            name: "Default".into(),
            description: "Ask before edits and commands, per your permission settings.".into(),
            role: ModeRole::Default,
        },
        ModeOption {
            id: "accept-edits".into(),
            name: "Accept edits".into(),
            description: "Approve file edits in the workspace without asking.".into(),
            role: ModeRole::AcceptEdits,
        },
        ModeOption {
            id: "auto".into(),
            name: "Auto".into(),
            description: "Approve edits and safe commands; ask before irreversible actions.".into(),
            role: ModeRole::Auto,
        },
        ModeOption {
            id: "plan".into(),
            name: "Plan".into(),
            description: "Plan carefully before executing a task.".into(),
            role: ModeRole::Plan,
        },
        bypass_permissions_mode(),
    ]
}

/// Default thinking levels advertised by `agy acp` before a session starts.
pub fn gemini_default_efforts() -> Vec<EffortOption> {
    vec![
        EffortOption {
            id: "low".into(),
            name: "Low".into(),
        },
        EffortOption {
            id: "medium".into(),
            name: "Medium".into(),
        },
        EffortOption {
            id: "high".into(),
            name: "High".into(),
        },
        EffortOption {
            id: "xhigh".into(),
            name: "Extra".into(),
        },
    ]
}

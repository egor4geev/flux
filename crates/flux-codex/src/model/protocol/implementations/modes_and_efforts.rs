//! The roles of mode IDs, the Bypass mode, the efforts' names and Codex's default modes and
//! efforts.

use flux_agent::{EffortOption, ModeOption, ModeRole, ModelOption};

/// Full access in an interactive chat. Apply both sandbox and approval policy per turn so
/// leaving this mode restores the selected restrictions without restarting the process.
pub const BYPASS_PERMISSIONS_MODE_ID: &str = "bypass-permissions";

pub fn format_effort_name(id: &str) -> String {
    match id {
        "none" => "None".into(),
        "minimal" => "Minimal".into(),
        "low" => "Low".into(),
        "medium" => "Medium".into(),
        "high" => "High".into(),
        "xhigh" => "Extra".into(),
        "max" => "Max".into(),
        "ultra" => "Ultra".into(),
        "persistent" => "Persistent".into(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        }
    }
}

/// Collects the ordered union of efforts supported across `models`, falling back to
/// [`codex_default_efforts`].
pub fn collect_efforts_from_models(models: &[ModelOption]) -> Vec<EffortOption> {
    let mut out: Vec<EffortOption> = Vec::new();
    for model in models {
        for effort in &model.efforts {
            if !out.iter().any(|existing| existing.id == effort.id) {
                out.push(effort.clone());
            }
        }
    }
    if out.is_empty() {
        codex_default_efforts()
    } else {
        out
    }
}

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

/// Default execution modes exposed for ChatGPT sessions in Flux.
pub fn codex_default_modes() -> Vec<ModeOption> {
    vec![
        ModeOption {
            id: "default".into(),
            name: "Default".into(),
            description: "Ask before edits and commands according to your approval policy.".into(),
            role: ModeRole::Default,
        },
        ModeOption {
            id: "accept-edits".into(),
            name: "Accept edits".into(),
            description: "Approve file edits in the workspace without asking.".into(),
            role: ModeRole::AcceptEdits,
        },
        ModeOption {
            id: "plan".into(),
            name: "Plan".into(),
            description: "Read-only planning before executing changes.".into(),
            role: ModeRole::Plan,
        },
        ModeOption {
            id: BYPASS_PERMISSIONS_MODE_ID.into(),
            name: "Bypass permissions".into(),
            description: "Allow full disk and network access without asking for approval.".into(),
            role: ModeRole::BypassPermissions,
        },
    ]
}

/// Default reasoning effort levels known before the first `model/list` completes.
pub fn codex_default_efforts() -> Vec<EffortOption> {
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

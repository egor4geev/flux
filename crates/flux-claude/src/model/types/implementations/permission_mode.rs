use crate::model::types::{ModeOption, ModeRole, PermissionMode};

impl PermissionMode {
    pub const ALL: [PermissionMode; 6] = [
        PermissionMode::Default,
        PermissionMode::AcceptEdits,
        PermissionMode::Plan,
        PermissionMode::DontAsk,
        PermissionMode::Auto,
        PermissionMode::BypassPermissions,
    ];

    pub fn wire(self) -> &'static str {
        match self {
            PermissionMode::Default => "default",
            PermissionMode::AcceptEdits => "acceptEdits",
            PermissionMode::Plan => "plan",
            PermissionMode::DontAsk => "dontAsk",
            PermissionMode::Auto => "auto",
            PermissionMode::BypassPermissions => "bypassPermissions",
        }
    }

    pub fn from_wire(name: &str) -> Option<Self> {
        Some(match name {
            "default" | "manual" => PermissionMode::Default,
            "acceptEdits" => PermissionMode::AcceptEdits,
            "plan" => PermissionMode::Plan,
            "dontAsk" => PermissionMode::DontAsk,
            "auto" => PermissionMode::Auto,
            "bypassPermissions" => PermissionMode::BypassPermissions,
            _ => return None,
        })
    }

    pub fn role(self) -> ModeRole {
        match self {
            PermissionMode::Default => ModeRole::Default,
            PermissionMode::AcceptEdits => ModeRole::AcceptEdits,
            PermissionMode::Plan => ModeRole::Plan,
            PermissionMode::DontAsk => ModeRole::DontAsk,
            PermissionMode::Auto => ModeRole::Auto,
            PermissionMode::BypassPermissions => ModeRole::BypassPermissions,
        }
    }

    pub fn to_option(self) -> ModeOption {
        let (name, description) = match self {
            PermissionMode::Default => ("Ask before edits", "Ask before edits and commands"),
            PermissionMode::AcceptEdits => (
                "Accept edits",
                "Approve edits in the project without asking",
            ),
            PermissionMode::Plan => ("Plan mode", "Explore and present a plan before editing"),
            PermissionMode::DontAsk => ("Allowed only", "Deny anything not allowed in advance"),
            PermissionMode::Auto => (
                "Auto mode",
                "Classifier approves safe actions automatically",
            ),
            PermissionMode::BypassPermissions => {
                ("Bypass permissions", "Skip all permission checks")
            }
        };
        ModeOption {
            id: self.wire().to_string(),
            name: name.to_string(),
            description: description.to_string(),
            role: self.role(),
        }
    }
}

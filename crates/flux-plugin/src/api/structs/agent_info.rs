//! A coding agent configured in Flux (API 0.7, `agents`).

/// A coding agent configured in Flux (API 0.7, `agents`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentInfo {
    pub id: String,
    pub name: String,
    pub full_name: String,
    pub icon: String,
    pub enabled: bool,
    pub ready: bool,
    pub is_default: bool,
    pub supports_limits: bool,
}

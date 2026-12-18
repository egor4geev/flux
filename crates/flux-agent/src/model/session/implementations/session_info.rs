use crate::model::session::SessionInfo;
use crate::types::ModeRole;

impl SessionInfo {
    /// Semantic role of the currently active mode, falling back to [`ModeRole::Default`].
    pub fn current_mode_role(&self) -> ModeRole {
        self.available_modes
            .iter()
            .find(|option| option.id == self.mode)
            .map(|option| option.role)
            .unwrap_or_else(|| match self.mode.as_str() {
                "acceptEdits" | "accept-edits" => ModeRole::AcceptEdits,
                "plan" => ModeRole::Plan,
                "auto" => ModeRole::Auto,
                "dontAsk" => ModeRole::DontAsk,
                "bypassPermissions" => ModeRole::BypassPermissions,
                _ => ModeRole::Default,
            })
    }
}

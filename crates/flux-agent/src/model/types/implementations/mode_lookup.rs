//! Finding an agent's mode by its semantic role.

use crate::model::types::{ModeOption, ModeRole};

/// Finds the first mode matching `role`.
pub fn find_mode_by_role(modes: &[ModeOption], role: ModeRole) -> Option<&ModeOption> {
    modes.iter().find(|mode| mode.role == role)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_lookup_by_role_works() {
        let modes = vec![
            ModeOption {
                id: "default".into(),
                name: "Default".into(),
                description: String::new(),
                role: ModeRole::Default,
            },
            ModeOption {
                id: "accept-edits".into(),
                name: "Accept edits".into(),
                description: String::new(),
                role: ModeRole::AcceptEdits,
            },
            ModeOption {
                id: "plan".into(),
                name: "Plan".into(),
                description: String::new(),
                role: ModeRole::Plan,
            },
        ];
        assert_eq!(
            find_mode_by_role(&modes, ModeRole::AcceptEdits).map(|m| m.id.as_str()),
            Some("accept-edits")
        );
        assert_eq!(
            find_mode_by_role(&modes, ModeRole::Plan).map(|m| m.id.as_str()),
            Some("plan")
        );
        assert!(find_mode_by_role(&modes, ModeRole::BypassPermissions).is_none());
    }
}

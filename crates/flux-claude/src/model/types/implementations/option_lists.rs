//! The permission modes and effort levels as the options the chat offers.

use crate::model::types::{Effort, EffortOption, ModeOption, PermissionMode};

/// All Claude permission modes as [`ModeOption`]s.
pub fn claude_modes() -> Vec<ModeOption> {
    PermissionMode::ALL
        .into_iter()
        .map(PermissionMode::to_option)
        .collect()
}

/// All Claude effort levels as [`EffortOption`]s.
pub fn claude_efforts() -> Vec<EffortOption> {
    Effort::ALL.into_iter().map(Effort::to_option).collect()
}

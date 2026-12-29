use crate::AccessDecision;

/// User interaction with a board's inline network permission controls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardNetworkAction {
    Decide {
        token: u64,
        decision: AccessDecision,
    },
    Revoke {
        grant_id: String,
    },
    TogglePanel,
    ClosePanel,
}

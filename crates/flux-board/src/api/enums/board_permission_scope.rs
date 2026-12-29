/// Stable board ownership boundary for persistent exact-URL network grants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardPermissionScope {
    Chat {
        project: String,
        agent_id: String,
        session_id: String,
        board_id: String,
    },
    Saved {
        saved_board_id: String,
    },
}

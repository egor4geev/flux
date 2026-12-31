/// Stable board ownership boundary for persistent permissions of sites.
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
    /// The common list of every board (Settings → Boards).
    Shared,
}

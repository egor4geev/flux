use crate::PREVIEW_ID;
use crate::api::BoardPermissionScope;
use crate::model::implementations::sha256::sha256_hex;

impl BoardPermissionScope {
    /// Local previews and empty identifiers are never eligible for persistent permissions.
    pub fn is_allowed(&self) -> bool {
        match self {
            Self::Chat {
                project,
                agent_id,
                session_id,
                board_id,
            } => {
                !project.trim().is_empty()
                    && !agent_id.trim().is_empty()
                    && !session_id.trim().is_empty()
                    && !board_id.trim().is_empty()
                    && board_id != PREVIEW_ID
            }
            Self::Saved { saved_board_id } => {
                !saved_board_id.trim().is_empty() && saved_board_id != PREVIEW_ID
            }
            Self::Shared => true,
        }
    }

    /// Opaque SHA-256 key uniquely binding this project/chat/board or saved-board scope.
    pub fn scope_key(&self) -> String {
        match self {
            Self::Chat {
                project,
                agent_id,
                session_id,
                board_id,
            } => sha256_hex(&[
                b"flux-board-scope-chat-v1\0",
                project.as_bytes(),
                b"\0",
                agent_id.as_bytes(),
                b"\0",
                session_id.as_bytes(),
                b"\0",
                board_id.as_bytes(),
            ]),
            Self::Saved { saved_board_id } => {
                sha256_hex(&[b"flux-board-scope-saved-v1\0", saved_board_id.as_bytes()])
            }
            Self::Shared => sha256_hex(&[b"flux-board-scope-shared-v1\0"]),
        }
    }

    /// Chat-session group key so deleting a chat prunes all of its boards' saved permissions.
    pub fn session_key(&self) -> Option<String> {
        match self {
            Self::Chat {
                project,
                agent_id,
                session_id,
                ..
            } => Some(Self::chat_session_key(project, agent_id, session_id)),
            Self::Saved { .. } | Self::Shared => None,
        }
    }

    pub fn chat_session_key(project: &str, agent_id: &str, session_id: &str) -> String {
        sha256_hex(&[
            b"flux-board-session-v1\0",
            project.as_bytes(),
            b"\0",
            agent_id.as_bytes(),
            b"\0",
            session_id.as_bytes(),
        ])
    }
}

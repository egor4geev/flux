use std::sync::Arc;

use lsp_types::ApplyWorkspaceEditParams;

use crate::services::client::Reply;

/// The server's request to apply a workspace edit. Answer it once with [`ApplyEdit::respond`];
/// dropped unanswered (every clone gone), it is answered "not applied", so the server never waits
/// forever.
#[derive(Clone)]
pub struct ApplyEdit {
    pub params: ApplyWorkspaceEditParams,
    pub(in crate::services::client) reply: Arc<Reply>,
}

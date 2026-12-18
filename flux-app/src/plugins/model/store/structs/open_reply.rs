use std::path::PathBuf;
use std::sync::mpsc::Sender;

use flux_plugin::runtime::EditorReply;

/// The reply to `editors.open`: the document's id once it is open; an error when the opening
/// fails (the callback that would reply is dropped).
pub(in crate::plugins::model::store) struct OpenReply {
    pub(in crate::plugins::model::store) reply: Option<Sender<EditorReply>>,
    pub(in crate::plugins::model::store) path: PathBuf,
}

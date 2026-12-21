use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::AtomicI64;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use futures::channel::mpsc::UnboundedSender;
use serde_json::Value;

use crate::api::ServerEvent;
use crate::output::ServerLog;
#[cfg(doc)]
use crate::services::client::LanguageServer;
use crate::services::client::State;
use crate::services::transport::Stderr;
use crate::services::watch::Watchers;

pub(in crate::services::client) struct Shared {
    pub(in crate::services::client) name: String,
    /// Answers to `workspace/configuration`, by section; the user may change them while the server
    /// runs ([`LanguageServer::set_settings`]).
    pub(in crate::services::client) settings: Mutex<Value>,
    pub(in crate::services::client) root_uri: lsp_types::Uri,
    pub(in crate::services::client) root_name: String,
    pub(in crate::services::client) writer: Sender<Vec<u8>>,
    pub(in crate::services::client) events: UnboundedSender<ServerEvent>,
    pub(in crate::services::client) state: Mutex<State>,
    pub(in crate::services::client) next_id: AtomicI64,
    /// `None` once killed by us.
    pub(in crate::services::client) child: Mutex<Option<Child>>,
    pub(in crate::services::client) stderr: Arc<Stderr>,
    pub(in crate::services::client) log: bool,
    /// What the server said, for "Show Log".
    pub(in crate::services::client) output: Arc<ServerLog>,
    /// The workspace root: string globs that aren't absolute are matched under it.
    pub(in crate::services::client) root: PathBuf,
    /// Files the server registered to watch.
    pub(in crate::services::client) watchers: Mutex<Watchers>,
}

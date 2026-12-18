use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use flux_lsp::config::ServerConfig;
use futures::channel::oneshot;
use gpui::{EntityId, Subscription, WeakEntity};

use crate::editor::Editor;
use crate::editor::lsp::status;
use crate::editor::model::lsp::store::{ActivationKey, Server};

pub struct LspStore {
    /// Project root: the workspace root of every server, when there is one.
    pub(in crate::editor::model::lsp::store) root: Option<PathBuf>,
    /// The servers the language plugins bring ([`crate::base::contributions::servers`]), with the user's
    /// settings over them ([`crate::editor::lsp::settings::configs`]).
    pub(in crate::editor::model::lsp::store) configs: Vec<ServerConfig>,
    /// The user's settings of servers (`lsp` in `settings.json`) the configs were made with: a
    /// change of a server's tells the user what happened to it (part 10.5).
    pub(in crate::editor::model::lsp::store) user_settings:
        serde_json::Map<String, serde_json::Value>,
    /// Servers whose own command (`lsp.<server>.command`) wasn't found, as told: once, not at every
    /// file opened.
    pub(in crate::editor::model::lsp::store) missing_commands: HashSet<(String, String)>,
    pub(in crate::editor::model::lsp::store) servers: Vec<Server>,
    /// Registered editors: each has one release observer, whatever its path changes.
    pub(in crate::editor::model::lsp::store) registered: HashSet<EntityId>,
    /// The registered editors themselves: when the plugins bring other servers, their documents
    /// are opened on the new ones.
    pub(in crate::editor::model::lsp::store) editors: Vec<WeakEntity<Editor>>,
    pub(in crate::editor::model::lsp::store) next_server_id: u64,
    /// Callers waiting for the next diagnostics of a file ([`LspStore::wait_diagnostics`]).
    pub(in crate::editor::model::lsp::store) waiters: Vec<(PathBuf, oneshot::Sender<()>)>,
    /// Orders background documents by last use.
    pub(in crate::editor::model::lsp::store) background_clock: u64,
    /// Watchers of the files the servers registered (part 10.5).
    pub(in crate::editor::model::lsp::store) watch: crate::editor::lsp::watch::WatchState,
    /// Whether a server with an `activation` (plugin API 0.4) is wanted, by server, root and the
    /// folder of the file's nearest `package.json`; cleared when such files change on disk.
    pub(in crate::editor::model::lsp::store) activation: RefCell<HashMap<ActivationKey, bool>>,
    /// Where the status item was drawn and whether the servers' popup is open (part 10.5).
    pub(crate) status_ui: status::StatusUi,
    pub(in crate::editor::model::lsp::store) _subscriptions: Vec<Subscription>,
}

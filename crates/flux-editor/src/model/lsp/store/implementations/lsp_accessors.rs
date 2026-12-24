use gpui::{App, Bounds, Entity, Pixels};

use crate::Editor;
use crate::model::lsp::store::{LspStore, Server, ServerKey, Status};

impl LspStore {
    /// Last painted screen bounds of the language server status bar item.
    pub fn status_bounds(&self) -> Option<Bounds<Pixels>> {
        self.status_ui.bounds()
    }

    /// The main server of the document, if it has stopped by itself, and whether it left a log.
    /// The others (a linter, a server of class names) say so in the status bar only: hints and
    /// navigation work without them.
    pub fn stopped_server(&self, editor: &Entity<Editor>, cx: &App) -> Option<(ServerKey, bool)> {
        let id = editor.entity_id();
        let stopped = |server: &&Server| {
            matches!(server.status, Status::Failed(_))
                && server.editors.iter().any(|known| known.entity_id() == id)
        };
        // Asked for on every frame: nothing has stopped, as a rule.
        self.servers.iter().find(stopped)?;
        let main = self.servers_for(editor.read(cx).document.path()?);
        let main = &main.first()?.name;
        let server = self
            .servers
            .iter()
            .filter(stopped)
            .find(|server| server.key.name == *main)?;
        Some((server.key.clone(), server.log.is_some()))
    }
}

use std::collections::HashSet;

use gpui::{AnyElement, Div};

use crate::editor::lsp::ServerKey;
use crate::editor::ui::lsp::status::{RowMotion, ServerRow};

impl RowMotion {
    /// The rows of this frame: what is gone is forgotten.
    pub(in crate::editor::ui::lsp::status) fn begin(&mut self, rows: &[ServerRow]) {
        let keys: HashSet<ServerKey> = rows.iter().map(|row| row.key.clone()).collect();
        self.states.retain(|key, _| keys.contains(key));
        self.first.get_or_insert(keys);
    }

    /// Whether the server `key` came after the popup opened.
    pub(in crate::editor::ui::lsp::status) fn came(&self, key: &ServerKey) -> bool {
        self.first
            .as_ref()
            .is_some_and(|first| !first.contains(key))
    }

    /// The state line of the server `key`, `kind` naming what it says.
    pub(in crate::editor::ui::lsp::status) fn state(
        &mut self,
        key: &ServerKey,
        kind: u64,
        line: Div,
    ) -> AnyElement {
        self.states
            .entry(key.clone())
            .or_default()
            .apply("lsp-row-state", kind, line)
    }
}

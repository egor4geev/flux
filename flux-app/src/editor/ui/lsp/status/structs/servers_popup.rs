use gpui::{Entity, FocusHandle, Subscription, WeakEntity};

use crate::editor::lsp::LspStore;
use crate::editor::ui::lsp::status::RowMotion;
use crate::workspace::Workspace;

/// The popup of the window's language servers.
pub struct ServersPopup {
    pub(in crate::editor::ui::lsp::status) store: Entity<LspStore>,
    pub(in crate::editor::ui::lsp::status) workspace: WeakEntity<Workspace>,
    /// The highlighted row: a server, or "Language Server Settings…" after them. The pointer moves
    /// it too, as in JetBrains' popups.
    pub(in crate::editor::ui::lsp::status) selected: usize,
    pub(in crate::editor::ui::lsp::status) focus_handle: FocusHandle,
    pub(in crate::editor::ui::lsp::status) motion: RowMotion,
    pub(in crate::editor::ui::lsp::status) _subscriptions: Vec<Subscription>,
}

use gpui::{Entity, FocusHandle, Subscription};

use crate::lsp::LspStore;
use crate::ui::lsp::status::RowMotion;

/// The popup of the window's language servers.
pub struct ServersPopup {
    pub(in crate::ui::lsp::status) store: Entity<LspStore>,
    /// The highlighted row: a server, or "Language Server Settings…" after them. The pointer moves
    /// it too, as in JetBrains' popups.
    pub(in crate::ui::lsp::status) selected: usize,
    pub(in crate::ui::lsp::status) focus_handle: FocusHandle,
    pub(in crate::ui::lsp::status) motion: RowMotion,
    pub(in crate::ui::lsp::status) _subscriptions: Vec<Subscription>,
}

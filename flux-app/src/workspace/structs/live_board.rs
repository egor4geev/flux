use crate::agents::{chat::AgentChat, session::AgentSession};
use gpui::{EntityId, WeakEntity};

/// One active native page. Epochs invalidate late events after replacing the view.
pub(in crate::workspace) struct LiveBoard {
    pub(in crate::workspace) diagnostics: std::collections::VecDeque<String>,
    pub(in crate::workspace) inspection_id: u32,
    pub(in crate::workspace) inspection: Option<futures::channel::oneshot::Sender<String>>,
    pub(in crate::workspace) access: crate::workspace::library::PageAccess,
    pub(in crate::workspace) owner: EntityId,
    pub(in crate::workspace) session: WeakEntity<AgentSession>,
    pub(in crate::workspace) chat: WeakEntity<AgentChat>,
    pub(in crate::workspace) id: String,
    pub(in crate::workspace) revision: u64,
    pub(in crate::workspace) document: flux_web::Document,
    pub(in crate::workspace) page: flux_web::NativePage,
    pub(in crate::workspace) ready: bool,
    pub(in crate::workspace) dark: bool,
    pub(in crate::workspace) palette: [u32; 7],
    pub(in crate::workspace) capture_size: Option<[f32; 2]>,
    pub(in crate::workspace) capture_timer: Option<gpui::Task<()>>,
    pub(in crate::workspace) capture_again: bool,
    pub(in crate::workspace) retried: bool,
    pub(in crate::workspace) snapshot_revision: Option<u64>,
}

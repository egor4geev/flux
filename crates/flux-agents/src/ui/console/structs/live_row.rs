use gpui::{Entity, SharedString};

use crate::model::console::LiveStrip;
use crate::session::AgentSession;

/// A strip under a session's row, and whose it is: a session's row speaks for its collapsed
/// subagents too.
#[derive(Clone)]
pub(in crate::ui::console) struct LiveRow {
    pub(in crate::ui::console) session: Entity<AgentSession>,
    pub(in crate::ui::console) strip: LiveStrip,
    /// The subagent's title.
    pub(in crate::ui::console) subagent: Option<SharedString>,
}

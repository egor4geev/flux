use std::collections::HashSet;
use std::path::PathBuf;

use flux_agent::EntryId;
use gpui::{FocusHandle, ScrollHandle, Subscription, WeakEntity};

use crate::chat::AgentChat;
use crate::ui::turns::review::ReviewFile;

/// The window "Review Changes".
pub struct TurnReview {
    pub(in crate::ui::turns::review) chat: WeakEntity<AgentChat>,
    /// The turn's end.
    pub(in crate::ui::turns::review) turn: EntryId,
    pub(in crate::ui::turns::review) can_rollback: bool,
    pub(in crate::ui::turns::review) root: PathBuf,
    /// The session's title, over the files.
    pub(in crate::ui::turns::review) title: String,
    /// `None` until they are read.
    pub(in crate::ui::turns::review) files: Option<Vec<ReviewFile>>,
    pub(in crate::ui::turns::review) selected: Option<PathBuf>,
    pub(in crate::ui::turns::review) side_by_side: bool,
    /// The changes the user accepted, by the file and the place in its text before the turn: they
    /// fold to a line.
    pub(in crate::ui::turns::review) accepted: HashSet<(PathBuf, u32, u32)>,
    /// Hunks already counted for `edit_accept` telemetry in this review session.
    pub(in crate::ui::turns::review) recorded_accepts: HashSet<(PathBuf, u32, u32)>,
    pub(in crate::ui::turns::review) focus: FocusHandle,
    pub(in crate::ui::turns::review) scroll: ScrollHandle,
    pub(in crate::ui::turns::review) _subscriptions: Vec<Subscription>,
}

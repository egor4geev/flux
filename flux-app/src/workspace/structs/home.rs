use gpui::{Entity, Subscription};

use crate::frame::start_screen::StartPage;

/// The start page over the whole window: a task for an agent, the chats to go on with, the recent
/// projects. A window with no project and nothing open shows it by itself; over a project it comes
/// with the mark in the title bar and goes with whatever is opened.
#[derive(Default)]
pub(in crate::workspace) struct Home {
    /// The user opened it over what the window has.
    pub(in crate::workspace) open: bool,
    /// The start page or the empty editor was in the last drawn frame.
    pub(in crate::workspace) drawn: bool,
    /// The page, from its first showing on: an unsent task waits in it for the next one.
    pub(in crate::workspace) page: Option<(Entity<StartPage>, Subscription)>,
    /// The page was in the last drawn frame: it isn't read again until it goes and comes back.
    pub(in crate::workspace) page_shown: bool,
}

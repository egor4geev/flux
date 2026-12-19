/// What the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Guide,
    /// What's New after an update, or from Help ([`whats_new`](crate::welcome::ui::whats_new)).
    WhatsNew,
}

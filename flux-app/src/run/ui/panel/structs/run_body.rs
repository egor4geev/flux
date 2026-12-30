use flux_run::{TestId, TestLaunch, TestProcess};
use gpui::{Entity, Subscription, Task};

use crate::terminal::TerminalView;
use crate::terminal::api::SpawnSpec;

/// What a tab has on the screen, and what runs for it.
pub(in crate::run::ui::panel) struct RunBody {
    /// The program's terminal, or the screen for the output of tests.
    pub(in crate::run::ui::panel) view: Entity<TerminalView>,
    pub(in crate::run::ui::panel) _view_events: Subscription,
    /// Starts in the same terminal when what runs before it has ended well.
    pub(in crate::run::ui::panel) next: Option<SpawnSpec>,
    /// The tests: how they were started, and their process with its events.
    pub(in crate::run::ui::panel) launch: Option<TestLaunch>,
    pub(in crate::run::ui::panel) tests: Option<(TestProcess, Task<()>)>,
    /// Whose output is on the screen (none — the whole run's), and how much of it.
    pub(in crate::run::ui::panel) written: (Option<TestId>, usize),
}

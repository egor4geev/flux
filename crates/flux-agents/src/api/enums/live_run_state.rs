/// How far what an agent runs has come.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveRunState {
    /// It is being built, or what runs before it still goes on.
    Preparing,
    Running,
    /// Tests: how many of them have ended, of how many (none — the runner hasn't said), and how many
    /// of those that ended failed.
    Testing {
        done: usize,
        of: Option<usize>,
        failed: usize,
    },
    /// A program under the debugger: the line it stands at ("parser.rs:142"; none — it runs), and
    /// whether the user has taken it over: then the agent waits.
    Debugging {
        place: Option<String>,
        taken: bool,
    },
}

use flux_run::TestLaunch;

use crate::terminal::api::SpawnSpec;

/// What a configuration starts.
#[derive(Debug)]
pub(crate) enum Prepared {
    /// Tests whose results Flux reads.
    Tests(TestLaunch),
    /// Any other command: it has a terminal.
    Program {
        /// Runs before it (`pre_launch`); the program starts when it ended well.
        before: Option<SpawnSpec>,
        main: SpawnSpec,
    },
}

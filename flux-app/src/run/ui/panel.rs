//! The run panel (⌘4): an island under the editor with a tab for each run. A program has a terminal
//! there; tests have their list and what each of them printed. The panel owns the processes: a run
//! ends with its tab.

mod structs {
    pub(super) mod ending_runs;
    pub(super) mod run_body;
    pub(super) mod run_panel;
}

mod implementations {
    mod ending;
    mod frame;
    mod output;
    mod run_panel;
    mod starting;
    mod stopping;
    mod tests_list;
}

use structs::ending_runs::EndingRuns;
use structs::run_body::RunBody;
pub(crate) use structs::run_panel::RunPanel;

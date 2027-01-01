//! What is known of a run of tests: which there are, how they are doing, what they printed.

mod structs {
    pub(super) mod failure;
    pub(super) mod failure_snapshot;
    pub(super) mod open_brackets;
    pub(super) mod output_log;
    pub(super) mod test_case;
    pub(super) mod test_run;
    pub(super) mod test_statuses;
}

mod implementations {
    pub(super) mod failure_snapshot;
    pub(super) mod locating;
    mod output_log;
    mod redaction;
    mod rows;
    mod test_run;
    mod test_statuses;
}

pub use implementations::failure_snapshot::failure_snapshot;
pub use implementations::locating::locate_test;
pub use structs::failure::Failure;
pub use structs::failure_snapshot::FailureSnapshot;
use structs::open_brackets::OpenBrackets;
pub use structs::output_log::OutputLog;
use structs::test_case::TestCase;
pub use structs::test_run::TestRun;
pub use structs::test_statuses::TestStatuses;

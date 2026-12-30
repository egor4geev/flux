//! The process of a run of tests: started, read into events, stopped.

mod structs {
    pub(super) mod program;
    pub(super) mod test_process;
}

mod implementations {
    mod test_process;
}

use structs::program::Program;
pub use structs::test_process::TestProcess;

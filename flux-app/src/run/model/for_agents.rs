//! Runs as the agents have them through Flux's tools (`workspace/run_tools.rs`): what they ask for
//! and the words of the answers. The words are for the model: plain English,
//! always the same.

mod enums {
    pub(super) mod fit;
}

mod implementations {
    pub(super) mod attaching;
    pub(super) mod choosing_tests;
    pub(super) mod words;
}

use enums::fit::Fit;
pub(crate) use implementations::attaching::attach_request;
pub(crate) use implementations::choosing_tests::{output_of, test_target};
pub(crate) use implementations::words::{failures, run_error, summary};

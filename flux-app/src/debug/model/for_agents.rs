//! Debugging as the agents have it through Flux's tools (`workspace/debug_tools.rs`): where the
//! program stands, its calls and its values as text. The words are for the model: plain English,
//! always the same.

mod enums {
    pub(super) mod pending_value;
}

mod structs {
    pub(super) mod stop_report;
    pub(super) mod value_parts;
    pub(super) mod value_tree;
}

mod implementations {
    pub(super) mod stack;
    pub(super) mod stop_report;
    pub(super) mod value_parts;
    pub(super) mod value_tree;
    pub(super) mod words;
}

use enums::pending_value::PendingValue;
use implementations::stack::place_words;
pub(crate) use implementations::stack::{missing_calls, stack_text};
pub(crate) use implementations::words::{debug_error, is_hit_condition, state_words};
pub(crate) use implementations::words::{is_delve_command, runs_delve_command};
use implementations::words::{reason_words, thread_words};
pub(crate) use structs::stop_report::StopReport;
pub(crate) use structs::value_parts::ValueParts;
pub(crate) use structs::value_tree::ValueTree;

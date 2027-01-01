//! Starting tests: which runner a command is, what it needs to tell its results, and how it is
//! asked for some of the tests only.

mod implementations {
    pub(super) mod cargo;
    pub(super) mod commands;
    pub(super) mod selection;
    pub(super) mod test_command;
    pub(super) mod test_launch;
}

pub(in crate::model) use implementations::commands::{go_folder, has};
pub(in crate::model) use implementations::selection::node_conflict;
pub use implementations::test_command::test_command;
pub use implementations::test_launch::test_launch;

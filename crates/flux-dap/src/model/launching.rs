//! From a run configuration to what an adapter is told: which adapter debugs it, what its command is
//! made of, which of several programs is meant, what the placeholders stand for. No processes here;
//! the disk is only asked whether a file is there.

mod structs {
    pub(super) mod artifact;
    pub(super) mod cargo_command;
    pub(super) mod filling;
    pub(super) mod go_command;
    pub(super) mod packages;
}

mod implementations {
    pub(super) mod artifact;
    mod cargo_command;
    pub(super) mod choosing;
    pub(super) mod commands;
    mod filling;
    mod go_command;
    pub(super) mod node_command;
    pub(super) mod python_command;
}

pub(crate) use implementations::artifact::chosen_artifact;
pub use implementations::choosing::adapter_for;
pub(crate) use implementations::choosing::program_name;
use implementations::commands::runs_something;
pub(crate) use implementations::commands::{cargo_command, is_python, node_script, own};
pub(crate) use implementations::node_command::served_package;
pub(crate) use implementations::python_command::{
    command_inside, python_target, script_interpreter,
};
pub(crate) use structs::artifact::Artifact;
pub(crate) use structs::cargo_command::CargoCommand;
pub(crate) use structs::filling::Filling;
pub(crate) use structs::go_command::GoCommand;
pub(crate) use structs::packages::Packages;

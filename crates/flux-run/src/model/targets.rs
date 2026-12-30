//! What can be run in a file: its `main`, its tests and their groups, the commands of a manifest.
//!
//! Every language finds them in the text by itself (`find`) and says what runs one of them; the
//! marks are made of both in one place (`marking`).

mod structs {
    pub(super) mod command;
    pub(super) mod found;
    pub(super) mod node_tests;
}

mod implementations {
    pub(super) mod cpp;
    pub(super) mod detection;
    pub(super) mod found;
    pub(super) mod go;
    pub(super) mod javascript;
    pub(super) mod makefile;
    pub(super) mod marking;
    pub(super) mod node_tests;
    pub(super) mod package_json;
    pub(super) mod python;
    pub(super) mod rust;
}

pub use implementations::detection::{detect_targets, may_have_targets};
use structs::command::Command;
use structs::found::Found;
use structs::node_tests::NodeTests;

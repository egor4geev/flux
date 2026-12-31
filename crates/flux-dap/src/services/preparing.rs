//! From the click to the adapter's process: all a session does before it can start.

mod structs {
    pub(super) mod built;
    pub(super) mod python;
    pub(super) mod task;
    pub(super) mod told;
}

mod enums {
    pub(super) mod binary;
}

mod implementations {
    pub(super) mod binary;
    pub(super) mod browser;
    pub(super) mod cargo;
    pub(super) mod custom;
    pub(super) mod environment;
    pub(super) mod go;
    pub(super) mod native;
    pub(super) mod node;
    mod packages;
    pub(super) mod preparation;
    pub(super) mod programs;
    pub(super) mod python;
    mod task;
}

use enums::binary::Binary;
pub use implementations::preparation::prepare;
use implementations::programs::{free_port, program_in};
use implementations::{binary, browser, cargo, custom, environment, go, native, node, python};
use structs::built::Built;
use structs::python::Python;
use structs::task::Task;
use structs::told::Told;

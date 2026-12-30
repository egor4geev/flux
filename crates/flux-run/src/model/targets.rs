//! What can be run in a file: its `main`, its tests and their groups, the commands of a manifest.

mod structs {
    pub(super) mod rust_unit;
}

mod implementations {
    pub(super) mod detection;
    pub(super) mod rust;
}

pub use implementations::detection::{detect_targets, may_have_targets};
use structs::rust_unit::RustUnit;

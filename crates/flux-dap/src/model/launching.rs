//! From a run configuration to what an adapter is told: which adapter debugs it, which file of the
//! command is the program, what the placeholders stand for. No processes here; the disk is only
//! asked whether a file is there.

mod structs {
    pub(super) mod filling;
}

mod implementations {
    pub(super) mod choosing;
    mod filling;
}

pub use implementations::choosing::adapter_for;
pub(crate) use structs::filling::Filling;

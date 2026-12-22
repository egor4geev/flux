//! What the running plugins take, for the memory report (release 0.9.0): each store's linear
//! memory now and at most, its compiled code, the programs it started.
//!
//! The counts cost nothing while nobody looks: the store's limiter ([`CountingLimits`]) adds what
//! the memories grow by to atomics, and [`snapshot`] reads them. A store registers itself when it
//! is made and leaves when it is dropped ([`Registration`]); an instance whose project root
//! changes gets a new store, and its counts start anew. The instances of a plugin run one compiled
//! code (`runtime::component`): the first of them listed counts it.

/// The structs, one per file.
mod structs {
    pub(super) mod code;
    pub(super) mod counting_limits;
    pub(super) mod registered;
    pub(super) mod registration;
    pub(super) mod usage;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod counting_limits;
    pub(super) mod memory_snapshot;
    pub(super) mod registration;
    pub(super) mod store_registry;
}

pub use implementations::memory_snapshot::snapshot;
pub(crate) use implementations::store_registry::Pids;
pub(crate) use structs::code::Code;
pub(crate) use structs::counting_limits::CountingLimits;
pub(crate) use structs::registration::Registration;
pub(crate) use structs::usage::Usage;

use implementations::store_registry::registry;
use structs::registered::Registered;

pub use crate::api::PluginMemory;

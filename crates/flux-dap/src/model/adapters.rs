//! The adapters Flux knows: its own, the plugins', the project's.

mod structs {
    pub(super) mod adapter_registry;
}

mod implementations {
    mod adapter_registry;
    pub(super) mod built_in;
}

use implementations::built_in::built_in;
pub use structs::adapter_registry::AdapterRegistry;

use wasmtime::Engine;
use wasmtime::component::Linker;

use crate::services::runtime::State;

// --- The engine ---

/// The engine and the linker every instance shares.
pub(in crate::services::runtime) struct Shared {
    pub(in crate::services::runtime) engine: Engine,
    pub(in crate::services::runtime) linker: Linker<State>,
}

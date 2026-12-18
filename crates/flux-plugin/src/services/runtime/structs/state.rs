use wasmtime::component::ResourceTable;
use wasmtime_wasi::WasiCtx;

use crate::host::HostState;
use crate::services::runtime::CallClock;

// --- The plugin's thread ---

/// The data of a plugin's store: the WASI context and what the API's functions need.
pub(crate) struct State {
    pub(in crate::services::runtime) wasi: WasiCtx,
    pub(in crate::services::runtime) table: ResourceTable,
    /// The limits, counting the memory for the report.
    pub(in crate::services::runtime) limits: crate::memory::CountingLimits,
    /// The store in the memory report's registry; leaves with the store.
    pub(in crate::services::runtime) _memory: crate::memory::Registration,
    /// The clock of the call in progress.
    pub(in crate::services::runtime) clock: CallClock,
    pub(crate) host: HostState,
}

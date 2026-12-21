use crate::services::wasm::Running;

#[derive(Default)]
pub(in crate::services::wasm) struct Watchdog {
    pub(in crate::services::wasm) running: Vec<Running>,
    pub(in crate::services::wasm) next_id: u64,
    /// The watchdog's thread is there.
    pub(in crate::services::wasm) started: bool,
}

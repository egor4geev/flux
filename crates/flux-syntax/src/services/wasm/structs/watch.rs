/// A parse of a WebAssembly grammar under the watchdog: when it outlives its deadline, the language
/// is marked failed. Dropping the guard (the parse returned) takes it off the watch.
pub(crate) struct Watch {
    pub(in crate::services::wasm) id: u64,
}

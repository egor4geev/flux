use wasmtime_wasi::{WasiCtxView, WasiView};

use crate::services::runtime::State;

impl WasiView for State {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

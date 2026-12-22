use std::sync::Arc;

use wasmtime::Store;
use wasmtime::component::Component;

use crate::host::{LogSignal, LogStream};
use crate::services::runtime::{Exports, RunnerConfig, State};

/// The plugin's store and instance; without code — neither, and calls do nothing.
pub(in crate::services::runtime) struct Runner {
    pub(in crate::services::runtime) store: Store<State>,
    pub(in crate::services::runtime) plugin: Option<Exports>,
    /// Shared with the plugin's other instances ([`crate::compiled::component`]).
    pub(in crate::services::runtime) component: Option<Arc<Component>>,
    pub(in crate::services::runtime) config: Arc<RunnerConfig>,
    pub(in crate::services::runtime) stdout: LogStream,
    pub(in crate::services::runtime) stderr: LogStream,
    pub(in crate::services::runtime) signal: Arc<LogSignal>,
}

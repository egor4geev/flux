use std::sync::Arc;

use crate::services::host::plugin_output::StreamInner;

/// The plugin's stdout or stderr: lines into its log. Stderr also keeps the last lines of the
/// current call: a panic's message is there when the call traps.
#[derive(Clone)]
pub(crate) struct LogStream(pub(in crate::services::host::plugin_output) Arc<StreamInner>);

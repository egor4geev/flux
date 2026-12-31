use flux_run::resolve_spec;

use crate::api::{Breakpoint, DebugError, DebugLaunch, DebugRequest};
use crate::model::adapters::AdapterRegistry;
use crate::model::launching::adapter_for;
use crate::services::preparing::custom;
use crate::services::session::Preparing;

/// Everything between the click and the adapter's process: what the command runs before its program,
/// the build, the adapter itself. Takes as long as they do: it is what [`DebugSession::start`] is
/// given to run in the session's thread.
///
/// `breakpoints` tell which program is meant when the command builds several.
///
/// [`DebugSession::start`]: crate::DebugSession::start
pub fn prepare(
    _preparing: &Preparing,
    adapters: &AdapterRegistry,
    request: &DebugRequest,
    _breakpoints: &[Breakpoint],
) -> Result<DebugLaunch, DebugError> {
    let adapter = adapter_for(adapters, &request.config).ok_or(DebugError::NoAdapter)?;
    let spec = resolve_spec(&request.config, &request.root).map_err(DebugError::Run)?;
    custom(adapter, request, &spec)
}

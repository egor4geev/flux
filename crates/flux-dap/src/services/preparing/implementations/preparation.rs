use crate::api::{Breakpoint, DebugError, DebugLaunch, DebugRequest};
use crate::model::adapters::AdapterRegistry;
use crate::model::launching::adapter_for;
use crate::services::preparing::{Task, custom, go, native, node, python};
use crate::services::session::Preparing;

/// Everything between the click and the adapter's process: what the command runs before its program,
/// the build, the adapter itself. Takes as long as they do: it is what [`DebugSession::start`] is
/// given to run in the session's thread.
///
/// `breakpoints` tell which program is meant when the command builds several.
///
/// [`DebugSession::start`]: crate::DebugSession::start
pub fn prepare(
    preparing: &Preparing,
    adapters: &AdapterRegistry,
    request: &DebugRequest,
    breakpoints: &[Breakpoint],
) -> Result<DebugLaunch, DebugError> {
    let adapter = adapter_for(adapters, &request.config).ok_or(DebugError::NoAdapter)?;
    let mut task = Task::new(preparing, adapter, request, breakpoints)?;
    if task.is_only_a_file() {
        // `./tool` may be a script, or a program of Go: what is in it tells.
        let id = native::own_adapter(&native::ready(&task)?).ok_or(DebugError::NoAdapter)?;
        task.adapter = adapters.get(id).unwrap_or(task.adapter);
    }
    // A plugin's adapter, and one the project has its own command for, are told what they say
    // themselves. Flux's own know more about their commands.
    let told = match task.adapter.id.as_str() {
        _ if !task.is_own() => custom::told(&task),
        "js-debug" => node::told(&task),
        "debugpy" => python::told(&task),
        "codelldb" => native::told(&task),
        "delve" => go::told(&task),
        _ => custom::told(&task),
    };
    told.map(|told| task.launch(told))
}

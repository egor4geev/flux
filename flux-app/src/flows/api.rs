//! What the automations domain exposes to the workspace: window hooks for plugin lookup, session
//! tabs and flow notifications.

/// The structs, one per file.
mod structs {
    pub(super) mod flow_workspace_host;
}

pub use structs::flow_workspace_host::FlowWorkspaceHost;

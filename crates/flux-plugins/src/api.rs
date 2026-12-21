//! What the plugins hand the rest of the window: the events of the plugins and of their page in
//! Settings, what a plugin is doing, the key of a tool window, the plugins' commands and tool
//! windows for the palette, what a context menu is opened on, and the plugins' tools of a Claude
//! session with a flow's filter, its reply and how a call ends.

/// The enums, one per file.
mod enums {
    pub(super) mod plugin_manager_event;
    pub(super) mod plugin_status;
    pub(super) mod plugin_store_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod flow_tool_reply;
    pub(super) mod menu_target;
    pub(super) mod palette_command;
    pub(super) mod palette_tool_window;
    pub(super) mod plugin_host;
    pub(super) mod plugin_report;
    pub(super) mod tool_key;
}

pub(crate) use crate::agents::api::{CallEnd, FlowToolFilter, PluginTool};
pub use enums::plugin_manager_event::PluginManagerEvent;
pub use enums::plugin_status::PluginStatus;
pub use enums::plugin_store_event::PluginStoreEvent;
pub use structs::flow_tool_reply::FlowToolReply;
pub use structs::menu_target::MenuTarget;
pub use structs::palette_command::PaletteCommand;
pub use structs::palette_tool_window::PaletteToolWindow;
pub use structs::tool_key::ToolKey;

pub use structs::plugin_host::{BuildInput, PluginHost, ProjectReply};
pub use structs::plugin_report::PluginReport;

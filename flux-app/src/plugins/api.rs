//! What the plugins hand the rest of the window: the events of the plugins and of their page in
//! Settings, what a plugin is doing, the key of a tool window, the plugins' commands and tool
//! windows for the palette, what a context menu is opened on, and the plugins' tools of a Claude
//! session with a flow's filter, its reply and how a call ends.

/// The enums, one per file.
mod enums {
    pub(super) mod call_end;
    pub(super) mod plugin_manager_event;
    pub(super) mod plugin_status;
    pub(super) mod plugin_store_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod flow_tool_filter;
    pub(super) mod flow_tool_reply;
    pub(super) mod menu_target;
    pub(super) mod palette_command;
    pub(super) mod palette_tool_window;
    pub(super) mod plugin_tool;
    pub(super) mod tool_key;
}

pub(crate) use enums::call_end::CallEnd;
pub(crate) use enums::plugin_manager_event::PluginManagerEvent;
pub(crate) use enums::plugin_status::PluginStatus;
pub(crate) use enums::plugin_store_event::PluginStoreEvent;
pub(crate) use structs::flow_tool_filter::FlowToolFilter;
pub(crate) use structs::flow_tool_reply::FlowToolReply;
pub(crate) use structs::menu_target::MenuTarget;
pub(crate) use structs::palette_command::PaletteCommand;
pub(crate) use structs::palette_tool_window::PaletteToolWindow;
pub(crate) use structs::plugin_tool::PluginTool;
pub(crate) use structs::tool_key::ToolKey;

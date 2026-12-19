//! The instance's state on the host side and the API's basic interfaces: the log, translations,
//! commands, notifications, dialogs, documents, the project, storage, settings, the status bar,
//! views.

/// The structs, one per file.
mod structs {
    pub(super) mod host_state;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod answers;
    pub(super) mod basic_interfaces;
    pub(super) mod host_state;
    pub(super) mod plugin_data;
    pub(super) mod project_search;
    pub(super) mod window_interfaces;
}

pub(crate) use implementations::answers::no_answer;
pub(crate) use implementations::host_state::SERVICE_IDS;
pub(crate) use structs::host_state::HostState;

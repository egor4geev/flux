//! Host commands, in-memory mirrors, agent prompts and replies, path components and environment rules.

/// The enums, one per file.
mod enums {
    pub(super) mod host_ui_command;
}
/// The structs, one per file.
mod structs {
    pub(super) mod agent_mirror;
    pub(super) mod flow_agent_directory;
    pub(super) mod flow_host_mirrors;
    pub(super) mod flow_region_provider;
    pub(super) mod mirror_state;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod agent_output;
    mod flow_agent_directory;
    mod flow_host_mirrors;
    mod flow_region_provider;
    pub(super) mod project_check;
    pub(super) mod worktrees;
}

pub(crate) use enums::host_ui_command::HostUiCommand;
pub(crate) use implementations::agent_output::{build_agent_prompt, parse_agent_output};
pub(in crate::flows) use implementations::project_check::is_safe_tainted_check_env_var;
pub(in crate::flows) use implementations::worktrees::{
    fnv1a64, sanitize_path_segment, worktrees_root,
};
pub(crate) use structs::agent_mirror::AgentMirror;
pub(in crate::flows) use structs::flow_agent_directory::FlowAgentDirectory;
pub(crate) use structs::flow_host_mirrors::FlowHostMirrors;
pub(in crate::flows) use structs::flow_region_provider::FlowRegionProvider;
use structs::mirror_state::MirrorState;

//! What the editor hands the rest of the window: the events of an editor, the diff viewer, the
//! merge tool and the language servers, the sides of a comparison, a plugin's proposal and its
//! answer, the places a server names, and the files Flux knows problems of.

/// The enums, one per file.
mod enums {
    pub(super) mod diff_side;
    pub(super) mod diff_view_event;
    pub(super) mod editor_event;
    pub(super) mod file_servers;
    pub(super) mod known_file;
    pub(super) mod lsp_event;
    pub(super) mod merge_view_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod agent_proposal;
    pub(super) mod diagnostics_changed;
    pub(super) mod location;
    pub(super) mod nav_target;
    pub(super) mod plugin_proposal;
    pub(super) mod plugin_proposal_answer;
}

pub(crate) use enums::diff_side::DiffSide;
pub(crate) use enums::diff_view_event::DiffViewEvent;
pub(crate) use enums::editor_event::EditorEvent;
pub(crate) use enums::file_servers::FileServers;
pub(crate) use enums::known_file::KnownFile;
pub(crate) use enums::lsp_event::LspEvent;
pub(crate) use enums::merge_view_event::MergeViewEvent;
pub(crate) use structs::diagnostics_changed::DiagnosticsChanged;
pub(crate) use structs::nav_target::NavTarget;
pub(crate) use structs::plugin_proposal::PluginProposal;
pub(crate) use structs::plugin_proposal_answer::PluginProposalAnswer;

pub use structs::location::Location;

pub use structs::agent_proposal::{AgentProposal, ProposalReply};

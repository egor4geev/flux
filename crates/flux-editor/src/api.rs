//! What the editor hands the rest of the window: the events of an editor, the diff viewer, the
//! merge tool and the language servers, the sides of a comparison, a plugin's proposal and its
//! answer, the places a server names, the files Flux knows problems of, and what the debugger shows in a text.

/// The enums, one per file.
mod enums {
    pub(super) mod breakpoint_event;
    pub(super) mod breakpoint_sign;
    pub(super) mod diff_side;
    pub(super) mod diff_view_event;
    pub(super) mod editor_event;
    pub(super) mod file_servers;
    pub(super) mod gutter_mark_state;
    pub(super) mod known_file;
    pub(super) mod lsp_event;
    pub(super) mod merge_view_event;
    pub(super) mod problem_visit;
    pub(super) mod problems_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod agent_proposal;
    pub(super) mod breakpoint_mark;
    pub(super) mod diagnostics_changed;
    pub(super) mod execution_mark;
    pub(super) mod gutter_mark;
    pub(super) mod inline_value;
    pub(super) mod location;
    pub(super) mod nav_target;
    pub(super) mod plugin_proposal;
    pub(super) mod plugin_proposal_answer;
}

pub use enums::breakpoint_event::BreakpointEvent;
pub use enums::breakpoint_sign::BreakpointSign;
pub use enums::diff_side::DiffSide;
pub use enums::diff_view_event::DiffViewEvent;
pub use enums::editor_event::EditorEvent;
pub use enums::file_servers::FileServers;
pub use enums::gutter_mark_state::GutterMarkState;
pub use enums::known_file::KnownFile;
pub use enums::lsp_event::LspEvent;
pub use enums::merge_view_event::MergeViewEvent;
pub use enums::problem_visit::ProblemVisit;
pub use enums::problems_event::ProblemsEvent;
pub use structs::breakpoint_mark::BreakpointMark;
pub use structs::diagnostics_changed::DiagnosticsChanged;
pub use structs::execution_mark::ExecutionMark;
pub use structs::gutter_mark::GutterMark;
pub use structs::inline_value::InlineValue;
pub use structs::nav_target::NavTarget;
pub use structs::plugin_proposal::PluginProposal;
pub use structs::plugin_proposal_answer::PluginProposalAnswer;

pub use structs::location::Location;

pub use structs::agent_proposal::{AgentProposal, ProposalReply};

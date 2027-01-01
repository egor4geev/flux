//! The types of the plugin API, generated from `wit/v0.12/flux-plugin.wit` (the current version):
//! the window builds and reads them (a view, a notification, an event) without knowing about
//! WebAssembly. Plugins built for an older version are answered by the same code
//! (`wit/v0.2` through `wit/v0.11`) through conversions to these types.
//!
//! And the crate's own contracts: the calls a plugin makes on the window, the app and its
//! automations and Claude sessions, and the values the window gets back (a scan, a candidate, a
//! log line, a plugin's memory).

/// The enums, one per file.
mod enums {
    pub(super) mod agents_call;
    pub(super) mod agents_reply;
    pub(super) mod approval_action;
    pub(super) mod automation_call;
    pub(super) mod automation_event;
    pub(super) mod automation_reply;
    pub(super) mod awake_mode;
    pub(super) mod candidate_kind;
    pub(super) mod editor_call;
    pub(super) mod editor_reply;
    pub(super) mod event_scope;
    pub(super) mod folder_access;
    pub(super) mod grammar_source_spec;
    pub(super) mod host_call;
    pub(super) mod install_spec;
    pub(super) mod instance_role;
    pub(super) mod menu_location;
    pub(super) mod menu_when;
    pub(super) mod message_kind;
    pub(super) mod notice_kind;
    pub(super) mod notification_display;
    pub(super) mod plugin_source;
    pub(super) mod project_access;
    pub(super) mod query_precedence;
    pub(super) mod region_state;
    pub(super) mod remote_answer;
    pub(super) mod remote_call;
    pub(super) mod remote_event;
    pub(super) mod remote_mode;
    pub(super) mod remote_reply;
    pub(super) mod request_kind;
    pub(super) mod session_state;
    pub(super) mod system_event;
    pub(super) mod tool_window_location;
    pub(super) mod trigger_source;
    pub(super) mod window_call;
    pub(super) mod window_reply;
}
/// The structs, one per file.
mod structs {
    pub(super) mod activation_spec;
    pub(super) mod agent_info;
    pub(super) mod agent_region;
    pub(super) mod approval_item;
    pub(super) mod automation_target;
    pub(super) mod bundled;
    pub(super) mod candidate;
    pub(super) mod choice_option;
    pub(super) mod debug_adapter_spec;
    pub(super) mod digest_item;
    pub(super) mod emitted_trigger;
    pub(super) mod engine_status;
    pub(super) mod flow_info;
    pub(super) mod flow_notice;
    pub(super) mod instance_config;
    pub(super) mod language_server_spec;
    pub(super) mod limits;
    pub(super) mod log_line;
    pub(super) mod media_attachment;
    pub(super) mod new_session;
    pub(super) mod permission_request;
    pub(super) mod plugin_memory;
    pub(super) mod plugin_message;
    pub(super) mod record_field;
    pub(super) mod remote_context;
    pub(super) mod remote_image;
    pub(super) mod remote_project;
    pub(super) mod remote_question;
    pub(super) mod remote_request;
    pub(super) mod remote_session;
    pub(super) mod remote_steps;
    pub(super) mod rollback_check;
    pub(super) mod scan;
    pub(super) mod scan_error;
    pub(super) mod system_state;
    pub(super) mod transcript_item;
    pub(super) mod trigger_sub;
    pub(super) mod turn_file;
    pub(super) mod turn_summary;
    pub(super) mod usage_group;
}

pub(crate) use crate::model::bindings;
pub use bindings::flux::plugin::{
    agent, agent_remote, agents, automation, contexts, diagnostics, dialogs, editors, events, git,
    http, i18n, links, log, media, notifications, picker, process, project, review, secrets,
    server, service, settings, status_bar, storage, system, tasks, terminal, timers, tools, types,
    ui,
};
pub use enums::agents_call::AgentsCall;
pub use enums::agents_reply::AgentsReply;
pub use enums::approval_action::ApprovalAction;
pub use enums::automation_call::AutomationCall;
pub use enums::automation_event::AutomationEvent;
pub use enums::automation_reply::AutomationReply;
pub use enums::awake_mode::AwakeMode;
pub use enums::candidate_kind::CandidateKind;
pub use enums::editor_call::EditorCall;
pub use enums::editor_reply::EditorReply;
pub use enums::event_scope::EventScope;
pub use enums::folder_access::FolderAccess;
pub use enums::grammar_source_spec::GrammarSourceSpec;
pub use enums::host_call::HostCall;
pub use enums::install_spec::InstallSpec;
pub use enums::instance_role::InstanceRole;
pub use enums::menu_location::MenuLocation;
pub use enums::menu_when::MenuWhen;
pub use enums::message_kind::MessageKind;
pub use enums::notice_kind::NoticeKind;
pub use enums::notification_display::NotificationDisplay;
pub use enums::plugin_source::PluginSource;
pub use enums::project_access::ProjectAccess;
pub use enums::query_precedence::QueryPrecedence;
pub use enums::region_state::RegionState;
pub use enums::remote_answer::RemoteAnswer;
pub use enums::remote_call::RemoteCall;
pub use enums::remote_event::RemoteEvent;
pub use enums::remote_mode::RemoteMode;
pub use enums::remote_reply::RemoteReply;
pub use enums::request_kind::RequestKind;
pub use enums::session_state::SessionState;
pub use enums::system_event::SystemEvent;
pub use enums::tool_window_location::ToolWindowLocation;
pub use enums::trigger_source::TriggerSource;
pub use enums::window_call::WindowCall;
pub use enums::window_reply::WindowReply;
pub use structs::activation_spec::ActivationSpec;
pub use structs::agent_info::AgentInfo;
pub use structs::agent_region::AgentRegion;
pub use structs::approval_item::ApprovalItem;
pub use structs::automation_target::AutomationTarget;
pub use structs::bundled::Bundled;
pub use structs::candidate::Candidate;
pub use structs::choice_option::ChoiceOption;
pub use structs::debug_adapter_spec::DebugAdapterSpec;
pub use structs::digest_item::DigestItem;
pub use structs::emitted_trigger::EmittedTrigger;
pub use structs::engine_status::EngineStatus;
pub use structs::flow_info::FlowInfo;
pub use structs::flow_notice::FlowNotice;
pub use structs::instance_config::InstanceConfig;
pub use structs::language_server_spec::LanguageServerSpec;
pub use structs::limits::Limits;
pub use structs::log_line::LogLine;
pub use structs::media_attachment::MediaAttachment;
pub use structs::new_session::NewSession;
pub use structs::permission_request::PermissionRequest;
pub use structs::plugin_memory::PluginMemory;
pub use structs::plugin_message::PluginMessage;
pub use structs::record_field::RecordField;
pub use structs::remote_context::RemoteContext;
pub use structs::remote_image::RemoteImage;
pub use structs::remote_project::RemoteProject;
pub use structs::remote_question::RemoteQuestion;
pub use structs::remote_request::RemoteRequest;
pub use structs::remote_session::RemoteSession;
pub use structs::remote_steps::RemoteSteps;
pub use structs::rollback_check::RollbackCheck;
pub use structs::scan::Scan;
pub use structs::scan_error::ScanError;
pub use structs::system_state::SystemState;
pub use structs::transcript_item::TranscriptItem;
pub use structs::trigger_sub::TriggerSub;
pub use structs::turn_file::TurnFile;
pub use structs::turn_summary::TurnSummary;
pub use structs::usage_group::UsageGroup;

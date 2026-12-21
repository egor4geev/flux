//! The agent contracts: identities, descriptors, settings, the factory and connection traits,
//! the events agents stream, and the requests, results and notices they hand over.

/// The enums, one per file.
mod enums {
    pub(super) mod agent_error;
    pub(super) mod agent_event;
    pub(super) mod agent_icon;
    pub(super) mod agent_status;
    pub(super) mod limit_status;
    pub(super) mod mcp_reply;
    pub(super) mod message_lifecycle;
    pub(super) mod mode_role;
    pub(super) mod notice;
    pub(super) mod pending_kind;
    pub(super) mod permission_option_kind;
    pub(super) mod priority;
    pub(super) mod proxy_config;
    pub(super) mod setting_kind;
    pub(super) mod shell_event;
    pub(super) mod task_status;
    pub(super) mod tool_call;
    pub(super) mod tool_state;
}
/// The structs, one per file.
mod structs {
    pub(super) mod agent_descriptor;
    pub(super) mod agent_settings;
    pub(super) mod auth_method;
    pub(super) mod background_task;
    pub(super) mod capabilities;
    pub(super) mod context_usage;
    pub(super) mod effort_option;
    pub(super) mod file_diff;
    pub(super) mod file_restore;
    pub(super) mod image_attachment;
    pub(super) mod install_option;
    pub(super) mod limit_group;
    pub(super) mod limit_window;
    pub(super) mod mode_option;
    pub(super) mod model_option;
    pub(super) mod permission_option;
    pub(super) mod question;
    pub(super) mod question_option;
    pub(super) mod rate_limits;
    pub(super) mod saved_session;
    pub(super) mod select_option;
    pub(super) mod session_catalog;
    pub(super) mod session_start_options;
    pub(super) mod setting_field;
    pub(super) mod slash_command;
    pub(super) mod task_item;
    pub(super) mod task_progress;
    pub(super) mod terminal_command;
    pub(super) mod tool_result;
    pub(super) mod tool_spec;
    pub(super) mod turn_file;
    pub(super) mod turn_summary;
    pub(super) mod user_input;
}
/// The traits, one per file.
mod traits {
    pub(super) mod agent_connection;
    pub(super) mod agent_factory;
}
/// The code of the types above: one file per type, named as the type's file.
mod implementations {
    mod agent_error;
    mod agent_settings;
    mod agent_status;
    mod context_usage;
    mod priority;
    mod task_status;
    mod tool_call;
}

pub use enums::agent_error::AgentError;
pub use enums::agent_event::AgentEvent;
pub use enums::agent_icon::AgentIcon;
pub use enums::agent_status::AgentStatus;
pub use enums::limit_status::LimitStatus;
pub use enums::mcp_reply::McpReply;
pub use enums::message_lifecycle::MessageLifecycle;
pub use enums::mode_role::ModeRole;
pub use enums::notice::Notice;
pub use enums::pending_kind::PendingKind;
pub use enums::permission_option_kind::PermissionOptionKind;
pub use enums::priority::Priority;
pub use enums::proxy_config::ProxyConfig;
pub use enums::setting_kind::SettingKind;
pub use enums::shell_event::ShellEvent;
pub use enums::task_status::TaskStatus;
pub use enums::tool_call::ToolCall;
pub use enums::tool_state::ToolState;
pub use structs::agent_descriptor::AgentDescriptor;
pub use structs::agent_settings::AgentSettings;
pub use structs::auth_method::AuthMethod;
pub use structs::background_task::BackgroundTask;
pub use structs::capabilities::Capabilities;
pub use structs::context_usage::ContextUsage;
pub use structs::effort_option::EffortOption;
pub use structs::file_diff::FileDiff;
pub use structs::file_restore::FileRestore;
pub use structs::image_attachment::ImageAttachment;
pub use structs::install_option::InstallOption;
pub use structs::limit_group::LimitGroup;
pub use structs::limit_window::LimitWindow;
pub use structs::mode_option::ModeOption;
pub use structs::model_option::ModelOption;
pub use structs::permission_option::PermissionOption;
pub use structs::question::Question;
pub use structs::question_option::QuestionOption;
pub use structs::rate_limits::RateLimits;
pub use structs::saved_session::SavedSession;
pub use structs::select_option::SelectOption;
pub use structs::session_catalog::SessionCatalog;
pub use structs::session_start_options::SessionStartOptions;
pub use structs::setting_field::SettingField;
pub use structs::slash_command::SlashCommand;
pub use structs::task_item::TaskItem;
pub use structs::task_progress::TaskProgress;
pub use structs::terminal_command::TerminalCommand;
pub use structs::tool_result::ToolResult;
pub use structs::tool_spec::ToolSpec;
pub use structs::turn_file::TurnFile;
pub use structs::turn_summary::TurnSummary;
pub use structs::user_input::UserInput;
pub use traits::agent_connection::AgentConnection;
pub use traits::agent_factory::AgentFactory;

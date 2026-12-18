//! Shared value types: agent identity, descriptors, capabilities, models, modes, thinking levels,
//! rate limits, context usage, slash commands, and user input.

/// The structs, one per file.
mod structs {
    pub(super) mod agent_id;
}
/// The code: the methods and conversions of the type above (named as its file), the lookup of a
/// mode by its role and the parsing of times.
mod implementations {
    mod agent_id;
    pub(super) mod mode_lookup;
    pub(super) mod time_parsing;
}

pub use crate::api::{
    AgentDescriptor, AgentIcon, BackgroundTask, Capabilities, ContextUsage, EffortOption,
    ImageAttachment, InstallOption, LimitGroup, LimitStatus, LimitWindow, MessageLifecycle,
    ModeOption, ModeRole, ModelOption, Priority, RateLimits, SessionCatalog, SlashCommand,
    UserInput,
};
pub use implementations::mode_lookup::find_mode_by_role;
pub use implementations::time_parsing::parse_time;
pub use structs::agent_id::AgentId;

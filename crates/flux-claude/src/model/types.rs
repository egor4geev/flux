//! Claude-specific mode/effort wire enums and JSON parsers, backed by [`flux_agent`] value types.

/// The enums, one per file.
mod enums {
    pub(super) mod effort;
    pub(super) mod permission_mode;
}
/// The code: the methods of the enums (named as their files), their option lists, the JSON parsers.
mod implementations {
    pub(super) mod catalog_parsing;
    mod effort;
    pub(super) mod option_lists;
    mod permission_mode;
    pub(super) mod rate_limit_parsing;
}

pub use enums::effort::Effort;
pub use enums::permission_mode::PermissionMode;
pub use flux_agent::types::{
    BackgroundTask, ContextUsage, EffortOption, ImageAttachment, LimitStatus, LimitWindow,
    ModeOption, ModeRole, ModelOption, Priority, RateLimits, SlashCommand, UserInput, parse_time,
};
pub use implementations::catalog_parsing::{command_from_json, model_from_json};
pub use implementations::option_lists::{claude_efforts, claude_modes};
pub use implementations::rate_limit_parsing::{rate_limits_from_event, rate_limits_from_usage};

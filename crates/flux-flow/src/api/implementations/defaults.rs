//! The serde defaults of the contracts' fields.

use crate::model::{DEFAULT_PAUSE_WAIT_SECS, DEFAULT_PROTECTED_BRANCHES, DEFAULT_STALE_AFTER_SECS};

pub(in crate::api) fn default_input_port() -> String {
    "in".to_string()
}

pub(in crate::api) fn default_pause_wait_secs() -> u64 {
    DEFAULT_PAUSE_WAIT_SECS
}

pub(in crate::api) fn default_stale_after_secs() -> u64 {
    DEFAULT_STALE_AFTER_SECS
}

pub(in crate::api) fn default_true() -> bool {
    true
}

pub(in crate::api) fn default_out_port() -> String {
    "out".to_string()
}

pub(in crate::api) fn default_ok_port() -> String {
    "ok".to_string()
}

pub(in crate::api) fn default_protected_branches() -> Vec<String> {
    DEFAULT_PROTECTED_BRANCHES
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

pub(in crate::api) fn default_max_turns() -> u32 {
    8
}

pub(in crate::api) fn default_agent_timeout_secs() -> u64 {
    300
}

pub(in crate::api) fn default_done_port() -> String {
    "done".to_string()
}

pub(in crate::api) fn default_body_template() -> String {
    "{{last.text}}".to_string()
}

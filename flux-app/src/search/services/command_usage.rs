//! What the command palette remembers (part 10.4): how often and how recently each command was
//! chosen in it, across all projects and windows — `~/Library/Application Support/flux/
//! command-usage.json` (`FLUX_COMMAND_USAGE_FILE` — another file; in a scenario without it, nothing
//! is read or written). With an empty query the palette starts with the frequent and recent
//! commands (as Recently Used of Find Action in JetBrains IDEs); with a query, usage adds to the
//! match.
//!
//! **Frecency.** Every choice adds 1 to the command's rank, and the rank halves every week the
//! command isn't chosen ([`HALF_LIFE_DAYS`]):
//!
//! ```text
//! frecency(now) = rank · 0.5^((now − last_used) / half-life)
//! a choice:       rank = frecency(now) + 1, last_used = now
//! ```
//!
//! So a command chosen five times yesterday comes before one chosen once an hour ago, and one chosen
//! twenty times two months ago has faded below both. The palette lists commands with a frecency of
//! at least [`MIN_RECENT`] in Recently Used (a single choice stays there about three weeks).
//!
//! **With a query** the match's own score is multiplied by `1 + MAX_BONUS · f / (f + 2)` (`f` — the
//! frecency): +10 % after one choice, approaching +30 % ([`MAX_BONUS`]) for a command in daily use.
//! Among matches of the same quality the used ones come first, and a match more than 30 % weaker
//! never overtakes a better one.
//!
//! Commands are keyed by their action's name (`editor::Save`); the plugins' commands by the plugin
//! and the command (`plugin:flux.todo/refresh`), their tool windows by the plugin and the window
//! (`plugin-window:flux.todo/todo`). The file keeps at most [`MAX_COMMANDS`] of them, the ones of
//! the highest frecency. A broken or missing file is an empty memory.

/// The structs, one per file.
mod structs {
    pub(super) mod usage;
    pub(super) mod usage_history;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    pub(super) mod global_history;
    pub(super) mod history_store;
    pub(super) mod ranking;
    pub(super) mod usage;
    pub(super) mod usage_history;
}

pub(crate) use implementations::global_history::{frecencies, init, record};
#[cfg(test)]
use implementations::history_store::parse;
use implementations::history_store::{load, store_path_for, to_json, write};
#[cfg(doc)]
use implementations::ranking::{MAX_BONUS, MIN_RECENT};
pub(crate) use implementations::ranking::{RECENT_LIMIT, rank_matches, recent};
#[cfg(doc)]
use implementations::usage::HALF_LIFE_DAYS;
#[cfg(doc)]
use implementations::usage_history::MAX_COMMANDS;
use structs::usage::Usage;
use structs::usage_history::CommandUsage;

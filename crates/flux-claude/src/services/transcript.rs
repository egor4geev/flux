//! Saved sessions of a project: `~/.claude/projects/<slug>/<session id>.jsonl`, where the slug is
//! the absolute project path with every character other than a letter or a digit replaced by `-`
//! (part 9.2: the session history, Resume, sessions after Flux restarts). The CLI writes them —
//! the terminal's sessions and Flux's alike; Flux only reads them.
//!
//! A transcript is one JSON object per line (PROTOCOL.md §11): the conversation's `user`,
//! `assistant`, `system` and `attachment` lines, chained by `parentUuid` (a rewind starts a new
//! branch: the active one ends with the last line), and bookkeeping lines (`custom-title`,
//! `ai-title`, `last-prompt`, `queue-operation`…). A subagent's conversation is a file of its own,
//! `<session id>/subagents/agent-<id>.jsonl`.

/// The enums, one per file.
mod enums {
    pub(super) mod user_line;
}
/// The structs, one per file.
mod structs {
    pub(super) mod titles;
    pub(super) mod transcript_reader;
    pub(super) mod turn;
}
/// The code: the methods of the types above (named as their files) and the free functions by purpose.
mod implementations {
    pub(super) mod session_listing;
    pub(super) mod session_loading;
    mod titles;
    pub(super) mod transcript_paths;
    mod transcript_reader;
    pub(super) mod user_line_reading;
}

use enums::user_line::UserLine;
pub use implementations::session_listing::list;
pub use implementations::session_loading::load;
pub use implementations::transcript_paths::{
    parent_of, project_dir, project_slug, projects_dir, transcript_path,
};
use implementations::user_line_reading::{first_prompt, shorten, strip_ansi, tag, user_line};
use structs::titles::Titles;
use structs::transcript_reader::Reader;
use structs::turn::Turn;

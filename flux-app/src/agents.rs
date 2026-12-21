//! Coding agents in a project window, from the sessions managed by `ClaudeStore` to the console and chat tabs.
//! Includes the message composer, transcripts, tools, proposed edits, session history and notifications.
//!
//! By layers: what other domains get (`api`), the actions (`actions`), state and decisions without a window
//! (`model`), the views (`ui`), and the agents' processes, the remote-work hub's transport, Flux's tools and
//! the system's notifications (`services`).

/// The actions around the editor, the sessions, the composer, the console and the cards, and their key bindings.
pub(crate) mod actions;
/// The events of a session, the hub, a chat and the console, limits, drafts and attachments, open sessions.
pub(crate) mod api;
/// State and decisions: the hub of the window's sessions, a session, its status, the history, fix requests,
/// card answers and rows, console filters and session rows, the remote-work hub, MCP tool schemas,
/// arguments and results, composer messages, suggestions and model choices, transcript rows, labels and thumbnail decoding.
mod model {
    pub(crate) mod cards;
    pub(crate) mod composer;
    pub(crate) mod console;
    pub(crate) mod fix_request;
    pub(crate) mod history;
    pub(crate) mod hub;
    pub(crate) mod session;
    pub(crate) mod status;
    pub(crate) mod store;
    pub(crate) mod tools;
    pub(crate) mod transcript;
}
/// Views: the chat, its transcript, composer, cards and search, the console, the history popup, a subagent's view,
/// the turns' buttons, a proposed edit's diff, the session's status indicators and tooltip, the country check's status,
/// the remote-work hub's settings handler.
mod ui {
    pub(crate) mod agent_view;
    pub(crate) mod cards;
    pub(crate) mod chat;
    pub(crate) mod composer;
    pub(crate) mod console;
    pub(crate) mod history;
    pub(crate) mod hub;
    pub(crate) mod proposal_diff;
    pub(crate) mod region_status;
    pub(crate) mod search;
    pub(crate) mod selection;
    pub(crate) mod status;
    pub(crate) mod transcript;
    pub(crate) mod turns;
}
/// Outside the window: agent probes, the store's cache and session listings, the history's files,
/// session files, shell commands and unload settings, the remote-work hub's transport and files (and its
/// stand-in for scenarios), Flux's MCP tools running in the window and on language servers, the system's
/// notifications, composer files and scenario inputs, transcript scenario settings and generated image files.
mod services {
    pub(crate) mod composer;
    pub(crate) mod history;
    pub(crate) mod hub;
    #[cfg(feature = "scenario")]
    pub(crate) mod hub_fake;
    pub(crate) mod session;
    pub(crate) mod store;
    pub(crate) mod system_notify;
    pub(crate) mod transcript;
}

pub(crate) use model::store::*;

/// The cards at their old path `agents::cards`.
pub(crate) mod cards {
    pub(crate) use super::model::cards::{
        deny, keep_planning, question_answers, request_title_for, suggestion_label, tool_details,
    };
    pub use super::ui::cards::{CardsState, has_focus, init, render, take_focus};
}

/// The message field at its old path `agents::composer`.
pub(crate) mod composer {
    pub use super::model::composer::{AgentTarget, EditorContext, Returned};
    pub(crate) use super::model::composer::{
        effort_short, follow_block, mode_role_label, model_label,
    };
    pub(crate) use super::ui::composer::ChooseAgent;
    pub use super::ui::composer::{Composer, init};
}

/// The console at its old path `agents::console`.
pub(crate) mod console {
    pub(crate) use super::api::{ClaudeConsoleEvent, SessionRef};
    pub use super::ui::console::{ClaudeConsole, init};
}

/// The remote-work hub at its old path `agents::hub`.
pub(crate) mod hub {
    #[cfg(feature = "scenario")]
    pub(crate) use super::model::hub::scenario_call;
    pub(crate) use super::model::hub::{handle, init, refresh_limits_if_stale, register_host};
    pub(crate) use super::services::hub::{post, run_action};
    pub(crate) use super::ui::hub::handle_agents;
}

/// A session at its old path `agents::session`: its model and unload timeout.
pub(crate) mod session {
    pub(crate) use super::model::session::{
        Attachment, ClaudeSession, EditPoint, FlowSessionPolicy, HiddenContext, SessionDraft,
        SessionEvent, with_attachments,
    };
    #[cfg(doc)]
    pub(crate) use super::model::session::{UNLOAD_AFTER, attachments_text};
    pub(crate) use super::services::session::unload_after;
}

/// Flux's MCP tools at their old path `agents::tools`.
pub(crate) mod tools {
    pub use super::model::tools::{
        Problem, Query, diagnostics_text, document_problems, format_symbols, hover_text, line_col,
        new_errors_note, normalized, one_file, open_request, places_heading, requested_path,
        resolve_position, shown, sort_problems, sorted_places, specs, symbol_query, word_at,
        write_open_file, write_place,
    };
}

/// The session's status at its old path `agents::status`: its model, indicators and tooltip.
pub(crate) mod status {
    pub(crate) use super::model::status::{GlanceState, Tone, activity, glance, phrase_for};
    pub(crate) use super::ui::status::{dot, glyph, tooltip};
}

/// The history at its old path `agents::history`: its model, its files and its popup.
pub(crate) mod history {
    pub(crate) use super::model::history::{
        ConsoleState, OpenSessions, SessionPlace, now_seconds, seconds, when,
    };
    pub(crate) use super::services::history::{
        apply_custom_titles, legacy_plugin_steps_path, load_console, load_open, load_session_title,
        plugin_steps_path, save_console, save_open, save_session_title,
    };
    pub(crate) use super::ui::history::{build_picker, init};
}

/// The conversation at its old path `agents::transcript`.
pub(crate) mod transcript {
    pub(crate) use super::model::transcript::{
        Item, agent_card_answer, agent_is_running, agent_totals_label, bash_body_texts,
        bubble_text, find_tool, find_user, first_line, format_duration, group_summary,
        image_format, is_minor, items, scope_entries, tool_image_filename, tool_summary,
    };
    pub use super::ui::transcript::{
        COLUMN_INSET, COLUMN_MAX_WIDTH, TranscriptState, column, init, render, sync,
    };
    pub(crate) use super::ui::transcript::{REVEALED_FADE, REVEALED_HOLD};
}

#[cfg(feature = "scenario")]
pub(crate) use services::hub_fake;
pub(crate) use services::store::{cached_agent_state, probe_agent};
pub(crate) use services::system_notify;
pub(crate) use ui::proposal_diff as diff;
pub(crate) use ui::{agent_view, chat, region_status, search, turns};

//! Coding agents in a project window, from the sessions managed by `AgentStore` to the console and chat tabs.
//! Includes the message composer, transcripts, tools, proposed edits, session history and notifications.
//!
//! By layers: what other domains get (`api`), the actions (`actions`), state and decisions without a window
//! (`model`), the views (`ui`), and the agents' processes, the remote-work hub's transport, Flux's tools and
//! the system's notifications (`services`).

/// The actions around the editor, the sessions, the composer, the console and the cards, and their key bindings.
pub mod actions;
/// The events of a session, the hub, a chat and the console, limits, drafts and attachments, open sessions.
pub mod api;
/// State and decisions: the hub of the window's sessions, a session, its status, the history, fix requests,
/// card answers and rows, console filters and session rows, the remote-work hub, MCP tool schemas,
/// arguments and results, composer messages, suggestions and model choices, transcript rows, labels and thumbnail decoding.
mod model {
    pub mod cards;
    pub mod composer;
    pub mod console;
    pub mod drafts;
    pub mod fix_request;
    pub mod history;
    pub mod hub;
    pub mod mailbox;
    pub mod progress;
    pub mod session;
    pub mod status;
    pub mod store;
    pub mod tools;
    pub mod transcript;
}
/// Views: the chat, its transcript, composer, cards and search, the console, the history popup, a subagent's view,
/// the turns' buttons, a proposed edit's diff, the session's status indicators and tooltip, the country check's status,
/// the remote-work hub's settings handler.
mod ui {
    pub mod agent_view;
    pub mod blocks;
    pub mod cards;
    pub mod chat;
    pub mod composer;
    pub mod console;
    pub mod history;
    pub mod hub;
    pub mod progress;
    pub mod proposal_diff;
    pub mod region_status;
    pub mod search;
    pub mod selection;
    pub mod status;
    pub mod transcript;
    pub mod turns;
}
/// Outside the window: agent probes, the store's cache and session listings, the history's files,
/// session files, shell commands and unload settings, the remote-work hub's transport and files (and its
/// stand-in for scenarios), the system's notifications, composer files and scenario inputs, transcript
/// scenario settings and generated image files.
mod services {
    pub mod chat_boards;
    pub(crate) mod chat_progress;
    pub(crate) mod chat_taint;
    pub mod composer;
    pub mod drafts;
    pub mod history;
    pub mod hub;
    #[cfg(feature = "scenario")]
    pub mod hub_fake;
    pub(crate) mod remote_photo;
    pub mod session;
    pub mod store;
    pub mod system_notify;
    pub mod transcript;
}

pub use model::store::*;

/// The cards at their old path `agents::cards`.
pub mod cards {
    pub(crate) use super::model::cards::{
        deny, keep_planning, question_answers, request_title_for, suggestion_label, tool_details,
    };
    pub use super::ui::cards::{CardsState, has_focus, init, render, take_focus};
}

/// Progress strip docked above the composer (part 2.1): steps, active question, board attention.
pub mod progress {
    pub use super::model::progress::{
        BoardHint, ProgressAction, ProgressActionKind, ProgressOption, ProgressOverride,
        ProgressQuestion, ProgressSnapshot, ProgressState, ProgressStep, StepState, StripKind,
        StripLayout, derive_snapshot,
    };
    pub use super::ui::progress::{
        ActionCallback, AnswerCallback, BoardCallback, ProgressBarState, StepCallback,
        question_fits, render,
    };
}

/// The message field at its old path `agents::composer`.
pub mod composer {
    pub(crate) use super::model::composer::follow_block;
    pub use super::model::composer::{AgentTarget, EditorContext, Returned};
    pub use super::model::composer::{effort_short, mode_role_label, model_label};
    pub(crate) use super::ui::composer::ChooseAgent;
    pub use super::ui::composer::{Composer, init};
}

/// The console at its old path `agents::console`.
pub mod console {
    pub use super::api::{AgentConsoleEvent, SessionRef};
    pub use super::ui::console::{AgentConsole, folder_submenu, init};
}

/// The remote-work hub at its old path `agents::hub`.
pub mod hub {
    #[cfg(feature = "scenario")]
    pub use super::model::hub::scenario_call;
    pub use super::model::hub::{handle, init, refresh_limits_if_stale, register_host};
    pub use super::services::hub::{post, run_action};
    pub use super::ui::hub::handle_agents;
}

/// Inter-agent mailbox queues and reactive wakeup routing (`agents::mailbox`).
pub mod mailbox {
    pub use super::model::mailbox::{
        EnqueueOutcome, Envelope, EnvelopeKind, MailboxAction, MailboxBook, MailboxState,
        PauseReason, TargetAvailability, TurnInitiator, extract_turn_reply, format_envelope_prompt,
        should_reply_to_parent,
    };
}

/// A session at its old path `agents::session`: its model and unload timeout.
pub mod session {
    pub use super::model::session::{
        AgentSession, Attachment, EditPoint, FlowSessionPolicy, HiddenContext, SessionDraft,
        SessionEvent, SubagentPolicy, with_attachments,
    };
    #[cfg(doc)]
    pub(crate) use super::model::session::{UNLOAD_AFTER, attachments_text};
    pub use super::services::session::unload_after;
}

/// Flux's MCP tools at their old path `agents::tools`.
pub mod tools {
    pub use super::model::tools::{
        AnswerPage, MAX_ANSWER_BYTES, MAX_TEST_TIMEOUT_SECONDS, MAX_VALUE_DEPTH, MAX_WAIT_SECONDS,
        Problem, Query, TEST_TIMEOUT_SECONDS, agent_status, delegation, diagnostics_text,
        document_problems, format_symbols, hover_text, is_board_tool, is_debug_tool, is_run_tool,
        is_subagent_tool, line_col, messages, new_errors_note, normalized, one_file, open_request,
        owns_child, places_heading, requested_path, resolve_position, shown, sort_problems,
        sorted_places, specs, symbol_query, word_at, write_open_file, write_place,
    };
}

/// The session's status at its old path `agents::status`: its model, indicators and tooltip.
pub mod status {
    pub(crate) use super::model::status::activity;
    pub use super::model::status::{GlanceState, Tone, glance, phrase_for};
    pub use super::ui::status::{dot, glyph, tooltip};
}

/// The history at its old path `agents::history`: its model, its files and its popup.
pub mod history {
    pub use super::model::history::{ChatFolder, OpenSessions, SessionPlace};
    pub(crate) use super::model::history::{ConsoleState, now_seconds, seconds, when};
    pub use super::services::chat_boards::flush_chat_boards;
    pub(crate) use super::services::history::{
        apply_custom_titles, load_console, load_open, load_session_title, save_console, save_open,
        save_session_title,
    };
    pub use super::services::history::{legacy_plugin_steps_path, plugin_steps_path};
    pub use super::ui::history::{SessionsPopup, init};
}

/// The conversation at its old path `agents::transcript`.
pub mod transcript {
    pub use super::model::transcript::format_duration;
    pub(crate) use super::model::transcript::{
        Item, agent_card_answer, agent_is_running, agent_totals_label, bash_body_texts,
        bubble_text, find_tool, find_user, first_line, group_summary, image_format, is_minor,
        items, scope_entries, tool_image_filename, tool_summary,
    };
    pub use super::ui::transcript::{
        COLUMN_INSET, TranscriptState, column, column_inset, init, render, sync,
    };
    pub(crate) use super::ui::transcript::{REVEALED_FADE, REVEALED_HOLD, typing_actions};
}

#[cfg(feature = "scenario")]
pub use services::hub_fake;
pub use services::store::{cached_agent_state, probe_agent};
pub use services::system_notify;
pub use ui::proposal_diff as diff;
pub use ui::{agent_view, chat, region_status, search, turns};

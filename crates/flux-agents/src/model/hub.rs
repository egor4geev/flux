//! The hub of Claude for remote work (API 0.6, the bot's part 1): every Claude session of every
//! window — and the unloaded ones of the pults — under the CLI's session id, for the plugins with
//! the `claude-remote` permission ([`flux_plugin::claude_remote`]). It carries out their calls
//! ([`handle`]) with the sessions' own methods, the ones the chat and the pult use, and tells the
//! plugins that watch what happens in the sessions ([`remote::broadcast`](flux_plugin::claude_remote::broadcast)).
//!
//! The hub is one for the app (a global entity). It follows every window's [`AgentStore`](crate::AgentStore) (made
//! and gone with its window) and every session in it. What a plugin sees of a session
//! ([`RemoteSession`](flux_plugin::claude_remote::RemoteSession)) is posted again only when it changed — compared with what was posted last,
//! at the session's and the store's events, never per frame. Claude's text and the groups of its
//! steps go out as they grow, at most [`TEXT_PACE`](crate::model::hub::implementations::agent_hub::TEXT_PACE) apart per session; requests, answers, turn ends
//! and failures at once. Nothing polls: with nothing happening the hub does nothing.
//!
//! Requests read as the chat's cards (their titles, «allow …» rows, the edit's diff) and answers go
//! the cards' way ([`crate::cards`]); a turn's rollback is the chat's without its dialog
//! ([`crate::turns`]): the plugin asks its user first. A session a plugin starts or resumes
//! gets its chat tab out of sight, in its project's window — opened in the background when no window
//! has the project. The computer's power, sleep and screen lock are [`flux_base::power`]'s.

/// Enums, one per file.
mod enums {
    pub(super) mod found;
}
/// Structs, one per file.
mod structs {
    pub(super) mod agent_hub;
    pub(super) mod followed_store;
    pub(super) mod global_hub;
    pub(super) mod posted_text;
    pub(super) mod watched;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod agent_hub;
    pub(super) mod availability;
    pub(super) mod dispatch;
    pub(super) mod events;
    mod following;
    mod global_hub;
    pub(super) mod host;
    pub(super) mod new_session;
    pub(super) mod requests;
    pub(super) mod run_requests;
    #[cfg(feature = "scenario")]
    pub(super) mod scenarios;
    pub(super) mod session_details;
    pub(super) mod steps;
    pub(super) mod turn_summary;
    pub(super) mod updates;
    mod watched;
}

use enums::found::Found;
use implementations::availability::projects;
use implementations::availability::region_state;
use implementations::availability::region_state_for;
use implementations::availability::remote_limits;
use implementations::dispatch::agent_display_name;
pub(crate) use implementations::dispatch::agents_list;
use implementations::dispatch::agents_list_from_stores;
use implementations::dispatch::global;
use implementations::dispatch::tell_default_agent;
pub use implementations::dispatch::{handle, init};
pub use implementations::events::refresh_limits_if_stale;
pub(crate) use implementations::host::open_agent_settings;
pub use implementations::host::register_host;
use implementations::host::{
    broadcast_agents_changed, open_project_roots, open_project_store, recent_projects,
};
use implementations::new_session::start_new;
use implementations::requests::flux_answer;
use implementations::requests::remote_request;
use implementations::run_requests::{answer_to, request_shown};
#[cfg(feature = "scenario")]
pub use implementations::scenarios::scenario_call;
use implementations::session_details::last_message_at;
use implementations::session_details::mode_role;
use implementations::session_details::no_session;
pub(crate) use implementations::session_details::relative;
use implementations::session_details::remote_context;
use implementations::session_details::remote_mode;
use implementations::session_details::seconds;
use implementations::session_details::session_model_name;
use implementations::session_details::unloaded_session;
use implementations::steps::group_steps;
pub(crate) use implementations::steps::transcript_items;
use implementations::turn_summary::exit_error;
use implementations::turn_summary::last_text;
use implementations::turn_summary::text_of;
use implementations::turn_summary::turn_end;
use implementations::turn_summary::turn_summary;
use implementations::updates::collect_generated_images;
use implementations::updates::completed_generations;
use implementations::updates::steps_event;
use implementations::updates::text_event;
use structs::agent_hub::AgentHub;
use structs::followed_store::FollowedStore;
use structs::global_hub::GlobalHub;
use structs::posted_text::PostedText;
use structs::watched::Watched;

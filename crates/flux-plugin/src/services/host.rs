//! The plugin API on Flux's side: the functions of the WIT interfaces a plugin calls, run on the
//! plugin's thread. What needs the window becomes a [`HostCall`] message (documents and
//! [`window`]'s interfaces wait for the window's reply; so do [`claude_remote`]'s calls, which
//! the app answers for the whole app); the rest — the log, translations, the project search,
//! storage, settings, the background work of [`http`], [`server`], [`process`], [`timers`],
//! [`secrets`], and the queries of [`tasks`] between plugins — is answered right here. Calls that name something the
//! manifest doesn't declare (a command, a status bar item, a tool window) are skipped with a
//! warning in the plugin's log: that's where the plugin's author looks. Calls the manifest's
//! permissions don't allow fail with an error that names the permission.

pub(crate) mod automation;
pub(crate) mod claude_remote;
mod http;
mod instance_state;
mod media;
mod plugin_output;
mod process;
mod secrets;
mod server;
mod service;
pub(crate) mod tasks;
mod timers;
mod tools;
mod window;

pub use process::login_env;

#[cfg(test)]
pub(crate) use http::test_overrides;
#[cfg(test)]
pub(crate) use window::{local_time_zone, local_utc_offset};

pub(crate) use instance_state::{HostState, SERVICE_IDS, no_answer};
pub(crate) use plugin_output::{LogSignal, LogStream};

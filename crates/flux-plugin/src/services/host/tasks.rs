//! `tasks` (API 0.6): the user's tasks between plugins. A plugin with `task-source = true` (a
//! tracker's) gives them: each of its instances joins the sources when its store is made and
//! leaves when it is gone ([`join`]). Another plugin with the `tasks` permission asks with `find`:
//! the query goes to every source plugin that runs — its service when it has one, else one of
//! its windows' instances — as `task-query`, straight into its queue; their `respond`s come back
//! to the asking thread, which waits up to [`FIND_TIMEOUT`] and merges the tasks in the sources'
//! order (by plugin id), each marked with the plugin that gave it (`source`). An instance never
//! gets its own query: it couldn't answer while it waits.
//!
//! `run` does one of a source's Claude actions on a task, in a project. The work is the project's
//! window's — Git, the tabs, Claude's chat — so the query goes to the source's instance in that
//! window, never to its service: the app gives the window, opened in the background when none has
//! the project and ready for the action ([`HostCall::ProjectWindow`]); the asking thread waits for
//! the source's instance there to join (it starts with the window), up to [`WINDOW_TIMEOUT`] for
//! both, then for the source's `started` up to [`RUN_TIMEOUT`]. A `started` of another plugin
//! than the one asked is dropped with a warning. The waits don't count toward the asker's time
//! limit.

/// The structs, one per file.
mod structs {
    pub(super) mod pending;
    pub(super) mod pending_run;
    pub(super) mod source;
    pub(super) mod source_instance;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod host_state;
    pub(super) mod pending_queries;
    pub(super) mod source;
    pub(super) mod task_sources;
    pub(super) mod tasks_host;
}

#[cfg(test)]
pub(crate) use implementations::pending_queries::test_run_timeouts;
pub(crate) use implementations::task_sources::join;
pub(crate) use structs::source::Source;

use implementations::pending_queries::{
    Answer, IDS, TOKENS, answering, queries, run_timeout, runs, spoken,
};
use implementations::task_sources::{instance_in, source_name, sources};
use structs::pending::Pending;
use structs::pending_run::PendingRun;
use structs::source_instance::SourceInstance;

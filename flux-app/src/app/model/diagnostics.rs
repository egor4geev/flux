//! Settings → Diagnostics: what Flux works with ([`Check`]) and what state it is in ([`Finding`]) — the settings
//! file, the catalog of plugins, Git, the agents' programs, the language servers.
//!
//! Decisions only: the facts come in, a word for the page comes out. A finding never holds what a report must not:
//! no account, no path, nothing of the project. The page shows what Flux knows already; only Check Everything
//! ([`Checks`](structs::checks::Checks)) asks anew.

/// The enums, one per file.
mod enums {
    pub(super) mod check;
    pub(super) mod finding;
}
/// The structs, one per file.
mod structs {
    pub(super) mod checks;
}
/// The code: the findings by their facts and the round of checks.
mod implementations {
    mod checks;
    pub(super) mod findings;
}

pub(crate) use enums::check::Check;
pub(crate) use enums::finding::Finding;
pub(crate) use implementations::findings::{agent, catalog, git, servers, settings_file};
pub(crate) use structs::checks::Checks;

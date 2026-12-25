//! Flux's own log (part 10.6), as JetBrains' `idea.log`: `~/Library/Logs/Flux/flux.log` — the
//! records of the `log` crate (gpui's warnings and errors among them, Flux's own from Info) and,
//! when nobody reads Flux's stderr (started from Finder, the Dock or `open`: stderr is
//! `/dev/null`), whatever Flux prints there — `eprintln!`, the panic messages. Started from a
//! terminal, or with stderr sent to a file or a pipe (`2> err.log`, the UI scenarios), stderr stays
//! where it was and the records go to both. Help → Show Log in Finder shows this run's log.
//!
//! The logs of the runs before are kept beside it: `flux.1.log` is the previous run's, up to
//! `flux.4.log`. A run that writes more than [`MAX_LOG_BYTES`] moves on to a new file the same way
//! (checked every few seconds), so the logs never take more than a few tens of MB.
//!
//! Two Flux processes at once (a build being tried next to the everyday one): the first one owns
//! `flux.log` — it holds a lock on `.flux.lock` while it runs (the system drops it when the process
//! ends, a crash too); another one writes `flux-<pid>.log`, leaves the first one's files alone, and
//! of the earlier second processes' logs keeps the last few.
//!
//! A panic leaves a crash report next to the log (`crash-<time>.txt`: the version, the Mac, the
//! thread, the message, where, the stack and the log's last lines) and a line in the log. A crash
//! of an earlier run is offered when the first window of the next launch is up — a notification
//! "Flux quit unexpectedly" with Report a Bug… (`feedback::report_bug`, the report filled in) and
//! Show in Finder — as IDE Internal Errors of JetBrains IDEs; a panic Flux survives (a worker
//! thread's) is offered at once as "Flux ran into an error". An offered report gets a hidden marker
//! (`.crash-<time>.txt.offered`, created atomically: two Flux processes don't both offer it); the
//! last [`KEEP_CRASHES`] reports are kept.
//!
//! `FLUX_LOG` sets the levels, as `RUST_LOG` does, simpler: `debug` (everything), `gpui=info`,
//! `flux_lsp=trace,warn`. `FLUX_LOG_DIR` puts the logs elsewhere; a UI scenario without it logs
//! into a fresh temporary folder (as its plugins live in one), and `FLUX_SCENARIO_PANIC` makes it
//! crash: `1` — on the main thread a moment after the start (Flux quits), `thread` — on a worker
//! thread (Flux survives).

/// The structs, one per file.
mod structs {
    pub(super) mod crash;
    pub(super) mod filter;
    pub(super) mod logger;
    pub(super) mod sink;
}
/// The code: the log's sink and filter, the log's files and lines, the crash reports, the
/// menu's action and the crash's notice.
mod implementations {
    pub(super) mod crash_notice;
    pub(super) mod crash_reports;
    mod filter;
    pub(super) mod log_files;
    mod logger;
    mod sink;
}

pub use implementations::crash_notice::ShowLog;
pub use implementations::crash_notice::init;
#[cfg(test)]
use implementations::crash_notice::notice;
use implementations::crash_reports::{
    HOME, KEEP_CRASHES, LIVE, MACHINE, clip, first_line, mark_offered, prune_crashes, read_report,
    set_panic_hook,
};
#[cfg(test)]
use implementations::crash_reports::{
    LOG_TAIL, MAX_BACKTRACE, crash_reports, follows_a_panic, log_tail, offered_marker,
    parse_report, report_text,
};
pub use implementations::crash_reports::{kept_crashes, take_unreported_crash};
#[cfg(test)]
use implementations::crash_reports::{take_unreported_in, tilde, trim_backtrace, write_report};
#[cfg(doc)]
use implementations::log_files::MAX_LOG_BYTES;
pub use implementations::log_files::dir;
pub use implementations::log_files::file;
pub use implementations::log_files::start;
use implementations::log_files::{
    DIR, KEEP_LOGS, KEEP_SECOND, KEEP_SECOND_RUNS, LOCK, MAIN_STEM, SINK,
};
use implementations::log_files::{
    file_stamp, header_line, is_flux, line, lock, prune_second_logs, report_time, rotate,
};
use implementations::log_files::{write_line, write_line_in_panic};
pub use structs::crash::Crash;
use structs::filter::Filter;
use structs::logger::Logger;
use structs::sink::Sink;

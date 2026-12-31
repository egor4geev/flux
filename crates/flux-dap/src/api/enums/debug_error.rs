use flux_run::RunError;

/// Why there is no session, or why it ended before its time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DebugError {
    /// No adapter debugs what the configuration runs.
    NoAdapter,
    /// The adapter isn't on the machine and Flux couldn't install it; `reason` — the installer's
    /// words.
    NotInstalled {
        adapter: String,
        reason: String,
    },
    /// A program the language needs isn't on the machine: `python3`, `cargo`.
    MissingProgram(String),
    /// The configuration can't run.
    Run(RunError),
    /// The project's `.flux/debug.toml`, or a `debug` table of a configuration, can't be read.
    Settings(String),
    /// The build before the program failed; its output has been said.
    Build {
        code: Option<i32>,
    },
    /// The build left nothing to debug: there are only libraries.
    NothingBuilt,
    /// The command runs several programs, and only one can be debugged; their names.
    Several(Vec<String>),
    /// The adapter's process didn't start.
    Spawn(String),
    /// The adapter refused, in its own words.
    Refused(String),
    /// The adapter hasn't answered in time; what it was asked.
    Silent(String),
    /// The adapter's process is gone; its last words.
    Lost(String),
    Canceled,
}

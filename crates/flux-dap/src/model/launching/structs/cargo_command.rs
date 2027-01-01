/// `cargo run`, `cargo test` or `cargo bench`, taken apart: what builds its program and what the
/// program is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CargoCommand {
    /// The arguments of the cargo that only builds.
    pub(crate) build: Vec<String>,
    /// It runs tests or benchmarks.
    pub(crate) tests: bool,
    /// Which toolchain of rustup's: `+nightly`.
    pub(crate) toolchain: Option<String>,
    /// The arguments of the program.
    pub(crate) args: Vec<String>,
}

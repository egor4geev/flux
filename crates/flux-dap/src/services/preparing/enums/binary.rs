/// What a file that is run is, by its first bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::services::preparing) enum Binary {
    /// A script; the name of its interpreter: `python3`, `node`, `bash`.
    Script(String),
    Go,
    /// Rust, C, C++ and whatever else compiles; `lines` — it, or a file next to it, knows its lines
    /// and variables.
    Native {
        lines: bool,
    },
}

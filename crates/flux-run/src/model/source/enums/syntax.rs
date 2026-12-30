/// How comments and strings are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::model) enum Syntax {
    Rust,
    /// JavaScript and TypeScript; JSON too.
    JavaScript,
    Python,
    Go,
    /// C and C++.
    C,
}

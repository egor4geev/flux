use crate::app::services::memory_report::report::OwnerKind;

/// A process Flux started for someone: the root of what is counted for them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub kind: OwnerKind,
    /// "Claude · Fix the parser", "Terminal · zsh", "Language server · rust-analyzer".
    pub label: String,
    pub pid: u32,
}

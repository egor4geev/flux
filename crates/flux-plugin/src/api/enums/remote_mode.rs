//! Claude's permission modes, as Flux names them.

/// Claude's permission modes, as Flux names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteMode {
    /// «Спрашивать».
    Ask,
    /// «Принимать правки».
    AcceptEdits,
    /// «План».
    Plan,
    /// «Без проверок».
    Bypass,
    /// Another mode of the CLI (refuse whatever asks, the classifier): shown, never set remotely.
    Other,
}

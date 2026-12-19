/// A process running in the terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessInfo {
    pub pid: u32,
    /// "zsh", "cargo", "vim".
    pub name: String,
}

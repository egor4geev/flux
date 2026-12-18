/// When a parse is started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseMode {
    /// Right after an edit: first synchronously within the budget; if it doesn't finish in time, in
    /// the background.
    AfterEdit,
    /// Opening a file, a language change, a re-parse after a background parse: background only.
    Background,
}

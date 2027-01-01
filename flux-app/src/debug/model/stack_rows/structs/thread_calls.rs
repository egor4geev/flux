use flux_dap::StackFrame;

/// A thread as its list shows it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ThreadCalls<'a> {
    /// What has been read of its calls, the innermost first; nothing — it runs.
    pub(crate) calls: &'a [StackFrame],
    /// There are more of them.
    pub(crate) more: bool,
    /// Its calls are shown.
    pub(crate) open: bool,
}

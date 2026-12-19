/// The compiled code a store runs: which code (the plugin's instances share one) and its bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Code {
    /// Tells the shared code apart; 0 for none.
    pub(crate) id: usize,
    pub(crate) bytes: usize,
}

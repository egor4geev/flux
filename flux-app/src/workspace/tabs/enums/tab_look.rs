/// How a tab looks in its strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum TabLook {
    /// In sight in the area with the keyboard: the accent.
    Active,
    /// In sight in another area: gray.
    Shown,
    /// Behind the one in sight.
    Behind,
}

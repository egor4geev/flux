//! How full a limit window is (`agents::store`).

/// How full a limit window is, for its color in the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitLevel {
    Normal,
    /// 80% and more.
    Warning,
    /// 95% and more.
    Critical,
}

#[allow(dead_code)] // The plugin API (stage 8) and the progress of background tasks use it.
/// A background task's progress: unknown ("Indexing…") or a fraction of the work done.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Progress {
    Indeterminate,
    /// 0.0 to 1.0.
    Fraction(f32),
}

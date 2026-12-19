//! Starting programs out of sight.

/// A program Flux starts for its own work, out of sight.
pub trait Background {
    /// On Windows a console program started by a windowed app opens a console window of its own:
    /// every git call would flash one. `CREATE_NO_WINDOW` gives it a console nobody sees. Elsewhere
    /// nothing changes.
    fn background(&mut self) -> &mut Self;
}

use crate::plugins::catalog::InstallProgress;

/// How the language of a tile is.
pub(in crate::welcome::ui::languages) enum TileState {
    /// Flux has it.
    Installed,
    Installing(InstallProgress),
    /// Its install from here didn't work: a click tries again.
    Failed,
    /// In the catalog: checked or not.
    Offered(bool),
}

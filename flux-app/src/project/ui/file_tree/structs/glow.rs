use std::path::PathBuf;
use std::time::Instant;

/// A row that has just arrived — a new file, a renamed, moved or copied one — glows so the eye
/// finds it ([`GLOW`]), from the moment its row shows.
///
/// [`GLOW`]: crate::project::ui::file_tree::implementations::file_tree_panel::GLOW
pub(in crate::project::ui::file_tree) struct Glow {
    pub(in crate::project::ui::file_tree) path: PathBuf,
    pub(in crate::project::ui::file_tree) asked: Instant,
    pub(in crate::project::ui::file_tree) since: Option<Instant>,
}

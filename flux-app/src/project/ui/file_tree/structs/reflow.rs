use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use crate::project::ui::file_tree::Gone;

/// Rows gliding to their places when the rows change under the eye — a directory opened or closed,
/// files that came, went or were renamed on disk (Claude, a build, a checkout): a row that moved is
/// drawn where it was and glides to its place ([`motion::SMOOTH`]); a row that came unfolds as the
/// rows below make way for it; the rows that went are drawn where they were, fading as the rows
/// below close over them. Kept by path and time: the rows are recycled.
///
/// [`motion::SMOOTH`]: crate::base::motion::SMOOTH
#[derive(Default)]
pub(in crate::project::ui::file_tree) struct Reflow {
    /// Rows that moved: where they started, in rows from their place (negative: above it), and
    /// when.
    pub(in crate::project::ui::file_tree) moved: HashMap<PathBuf, (f32, Instant)>,
    /// Rows that came on a refresh, and when.
    pub(in crate::project::ui::file_tree) came: HashMap<PathBuf, Instant>,
    /// Rows that went, and when.
    pub(in crate::project::ui::file_tree) went: Vec<Gone>,
}

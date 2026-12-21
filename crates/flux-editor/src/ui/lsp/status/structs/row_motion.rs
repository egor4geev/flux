use std::collections::{HashMap, HashSet};

use crate::lsp::ServerKey;
use crate::ui::lsp::status::Crossfade;

/// The popup's rows in motion: a server's state crossfades as it changes; a server that comes
/// while the popup is open fades in. The list's height glides ([`motion::glide_height`]) and the
/// popup hangs above the status bar by its bottom edge: its top edge moves smoothly as rows grow
/// (a project problem's cause line), come and go.
///
/// [`motion::glide_height`]: flux_base::motion::glide_height
#[derive(Default)]
pub(in crate::ui::lsp::status) struct RowMotion {
    pub(in crate::ui::lsp::status) states: HashMap<ServerKey, Crossfade>,
    /// The servers of the popup's first frame (`None` before it): they come with the popup.
    pub(in crate::ui::lsp::status) first: Option<HashSet<ServerKey>>,
}

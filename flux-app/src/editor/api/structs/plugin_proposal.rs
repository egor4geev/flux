//! A plugin's proposal shown in the diff viewer (`editor::diff_view`).

use std::path::PathBuf;
use std::sync::Arc;

use gpui::SharedString;

/// A plugin's proposal ([`DiffView::plugin_proposal`]): the answer goes out as
/// [`PluginProposalAnswer`].
///
/// [`DiffView::plugin_proposal`]: crate::editor::diff_view::DiffView::plugin_proposal
/// [`PluginProposalAnswer`]: crate::editor::diff_view::PluginProposalAnswer
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginProposal {
    pub plugin: Arc<str>,
    /// The plugin's name in the interface language: the banner and the tab say who proposes.
    pub name: SharedString,
    /// The plugin's id of the proposal.
    pub id: u64,
    /// The file, absolute.
    pub path: PathBuf,
    /// Flux writes the accepted text itself.
    pub apply: bool,
    /// The tab's title the plugin gave.
    pub title: Option<SharedString>,
}

//! The user's answer to a plugin's proposal in the diff viewer (`editor::diff_view`).

use crate::editor::api::PluginProposal;

/// The user answered a plugin's proposal: the accepted text (the right side as the user left it),
/// or none — rejected. A proposal closed without an answer sends nothing: `crate::plugins::review`
/// tells the plugin when the view goes ([`DiffView::unanswered_plugin_proposal`]).
///
/// [`DiffView::unanswered_plugin_proposal`]: crate::editor::diff_view::DiffView::unanswered_plugin_proposal
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginProposalAnswer {
    pub proposal: PluginProposal,
    pub accepted: Option<String>,
}

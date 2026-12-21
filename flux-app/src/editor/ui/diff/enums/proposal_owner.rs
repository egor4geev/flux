use gpui::{EntityId, SharedString};

use crate::base::icons::IconName;
use crate::editor::api::PluginProposal;
use crate::editor::api::ProposalReply;

/// Who proposes an edit, and where the answer goes.
pub(in crate::editor::ui::diff) enum ProposalOwner {
    /// A question of an agent's session (stage 9): `agent` — the agent's name in the interface
    /// ("Claude", "ChatGPT"), `glyph` — its mark; the banner, the caption and the tab say who
    /// proposes.
    Claude {
        session: EntityId,
        reply: ProposalReply,
        request: String,
        agent: SharedString,
        glyph: IconName,
    },
    /// A plugin's `review.propose` (part 8.2).
    Plugin(PluginProposal),
}

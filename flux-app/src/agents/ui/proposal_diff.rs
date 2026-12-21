//! An edit Claude proposes, in a diff tab: on the left the file as it is, on the right the proposal
//! (editable), hunks can be rejected one by one; Accept answers the CLI with the user's version,
//! Reject refuses it. The tab closes by itself when the question is answered elsewhere (the card
//! in the chat) or withdrawn. The view is the diff viewer's proposal mode
//! ([`DiffView::proposal`]).

use flux_agent::PendingKind;
use gpui::{App, AppContext, Context, Entity, Window};

use crate::agents::session::{ClaudeSession, SessionEvent};
use crate::editor::api::AgentProposal;
use crate::editor::diff_view::DiffView;
use crate::git::GitStore;

pub fn init(_cx: &mut App) {}

/// Builds a [`DiffView`] entity for `session`'s pending edit proposal `request`, or `None` if it
/// is no longer pending or applicable.
pub fn build(
    session: Entity<ClaudeSession>,
    request: String,
    git: Entity<GitStore>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Entity<DiffView>> {
    let (path, original, proposed) = {
        let model = session.read(cx).model();
        let pending = model.pending(&request)?;
        let PendingKind::Edit(proposal) = &pending.kind else {
            return None;
        };
        let Ok(proposed) = &proposal.proposed else {
            return None;
        };
        (
            proposal.path.clone(),
            proposal.original.clone(),
            proposed.clone(),
        )
    };
    Some(cx.new(|cx| {
        let proposal = proposal_owner(session, request, cx);
        DiffView::proposal(path, original, proposed, proposal, git, window, cx)
    }))
}

/// A reply keeps this session alive until the tab closes. Ignore withdrawals of other requests.
fn proposal_owner(
    session: Entity<ClaudeSession>,
    request: String,
    cx: &mut Context<DiffView>,
) -> AgentProposal {
    let withdrawal = cx.subscribe(&session, {
        let request = request.clone();
        move |view, _, event: &SessionEvent, cx| {
            if withdrawn(event, &request) {
                view.withdraw_proposal(cx);
            }
        }
    });
    AgentProposal {
        session: session.entity_id(),
        agent_id: session.read(cx).agent_id().as_str().to_string(),
        request,
        reply: Box::new(move |request, answer, cx| {
            session.update(cx, |session, cx| session.answer(request, answer, cx));
        }),
        withdrawal,
    }
}

fn withdrawn(event: &SessionEvent, request: &str) -> bool {
    match event {
        SessionEvent::PendingRemoved(id) => id == request,
        SessionEvent::Exited => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_matching_withdrawal_or_session_exit_closes_a_proposal() {
        let removed = SessionEvent::PendingRemoved("first".into());
        assert!(withdrawn(&removed, "first"));
        assert!(!withdrawn(&removed, "other"));
        assert!(withdrawn(&SessionEvent::Exited, "other"));
    }
}

//! Who makes the program go: whoever started the session, or the user who has taken it over from an
//! agent.

use gpui::{Context, EntityId};

use crate::debug::model::debugger::{Debugger, Session};
use crate::run::api::StartedBy;

impl Session {
    /// The session of the agent that started it; none — a person did.
    pub(crate) fn agent(&self) -> Option<EntityId> {
        self.by.agent()
    }

    /// An agent started it, and the user drives it now.
    pub(crate) fn is_taken(&self) -> bool {
        self.taken
    }

    /// Only an agent's session that goes on is taken over or given back. Whether anything changed.
    pub(in crate::debug::model::debugger) fn set_taken(&mut self, taken: bool) -> bool {
        if self.by.agent().is_none() || self.is_over() || self.taken == taken {
            return false;
        }
        self.taken = taken;
        true
    }

    /// The chat of `agent` is closed: what it debugged is the user's from now on. Whether it was its.
    pub(in crate::debug::model::debugger) fn is_left_by(&mut self, agent: EntityId) -> bool {
        let left = self.agent() == Some(agent);
        if left {
            self.by = StartedBy::Person;
            self.taken = false;
        }
        left
    }
}

impl Debugger {
    /// The user drives what the agent debugs from now on.
    pub(crate) fn take_over(&mut self, cx: &mut Context<Self>) {
        self.hand_to(true, cx);
    }

    /// The agent drives it again.
    pub(crate) fn give_back(&mut self, cx: &mut Context<Self>) {
        self.hand_to(false, cx);
    }

    /// The chat of the agent is gone: its breakpoints go too, and what it debugs is the user's.
    pub(crate) fn agent_left(&mut self, agent: EntityId, cx: &mut Context<Self>) {
        self.remove_agent_points(agent, None, cx);
        let session = self.session.as_mut();
        if session.is_some_and(|session| session.is_left_by(agent)) {
            cx.notify();
        }
    }

    fn hand_to(&mut self, person: bool, cx: &mut Context<Self>) {
        let session = self.session.as_mut();
        if session.is_some_and(|session| session.set_taken(person)) {
            cx.notify();
        }
    }
}

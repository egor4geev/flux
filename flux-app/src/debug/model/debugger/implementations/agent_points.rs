//! The breakpoints of the agents. They stand among the user's, but aren't kept with the project and
//! go with their agent's debugging; one the user has changed is the user's from then on.

use std::collections::HashSet;
use std::path::Path;

use flux_dap::{BreakpointDetails, BreakpointId};
use gpui::{Context, EntityId};

use crate::debug::Debugger;

impl Debugger {
    /// Takes away the breakpoints of the agent: the one at `place`, or all of them. How many there
    /// were.
    pub(crate) fn remove_agent_points(
        &mut self,
        agent: EntityId,
        place: Option<(&Path, usize)>,
        cx: &mut Context<Self>,
    ) -> usize {
        let is_there = |id: BreakpointId| {
            let point = self.breakpoints.get(id);
            point.is_some_and(|point| {
                place.is_none_or(|(path, line)| point.path == path && point.line == line)
            })
        };
        let owners = self.owners.iter();
        let gone: Vec<BreakpointId> = owners
            .filter(|(id, owner)| **owner == agent && is_there(**id))
            .map(|(id, _)| *id)
            .collect();
        for id in &gone {
            self.breakpoints.remove(*id);
            self.owners.remove(id);
            self.answers.remove(id);
            self.on_disk.remove(id);
        }
        if !gone.is_empty() {
            self.send_breakpoints();
            self.breakpoints_changed(cx);
        }
        gone.len()
    }

    /// Of the agents' breakpoints only those of `agent` stay; none — all go.
    pub(super) fn keep_points_of(&mut self, agent: Option<EntityId>, cx: &mut Context<Self>) {
        let owners: HashSet<EntityId> = self.owners.values().copied().collect();
        for owner in owners {
            if Some(owner) != agent {
                self.remove_agent_points(owner, None, cx);
            }
        }
    }

    /// The line has a breakpoint of the user or of another agent.
    pub(crate) fn has_point_of_others(&self, agent: EntityId, path: &Path, line: usize) -> bool {
        let point = self.breakpoints.at(path, line);
        point.is_some_and(|point| self.owners.get(&point.id) != Some(&agent))
    }

    /// Sets a breakpoint of the agent, or changes the one it has there. None — somebody else's is
    /// there: it stays as it is.
    pub(crate) fn set_agent_point(
        &mut self,
        agent: EntityId,
        path: &Path,
        line: usize,
        details: BreakpointDetails,
        cx: &mut Context<Self>,
    ) -> Option<BreakpointId> {
        if self.has_point_of_others(agent, path, line) {
            return None;
        }
        let id = self.breakpoints.set(path, line);
        self.owners.insert(id, agent);
        let described = self.breakpoints.describe(id, details);
        let enabled = self.breakpoints.enable(id, true);
        if described || enabled {
            self.answers.remove(&id);
        }
        self.send_breakpoints();
        self.breakpoints_changed(cx);
        Some(id)
    }
}

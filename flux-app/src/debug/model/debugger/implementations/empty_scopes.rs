use std::collections::HashMap;

use flux_dap::{DebugEvent, DebugStatus, FrameId, Scope, VariablePath, VariableRow};

use crate::debug::model::debugger::EmptyScopes;

impl EmptyScopes {
    pub(in crate::debug::model::debugger) fn hear(&mut self, event: &DebugEvent) {
        match event {
            DebugEvent::Scopes { frame, scopes } => {
                self.frames.insert(*frame, paths(scopes));
            }
            DebugEvent::Variables {
                of,
                page,
                variables,
            } if page.is_none_or(|(from, _)| from == 0) => {
                let mut known = self.frames.values().flatten();
                let Some((path, _)) = known.find(|(_, scope)| scope == of) else {
                    return;
                };
                // What couldn't be read tells why.
                let empty = variables.as_ref().is_ok_and(Vec::is_empty);
                self.answered.insert(*of, empty);
                match empty {
                    true => self.last.insert(path.clone()),
                    false => self.last.remove(path),
                };
            }
            // Everything is asked for anew at the next stop.
            DebugEvent::Status(DebugStatus::Running) => {
                self.frames.clear();
                self.answered.clear();
            }
            _ => {}
        }
    }

    /// The groups of the call are known, be there any or not.
    pub(in crate::debug::model::debugger) fn knows(&self, frame: Option<FrameId>) -> bool {
        frame.is_some_and(|frame| self.frames.contains_key(&frame))
    }

    /// The row of a call is a group with nothing in it.
    pub(in crate::debug::model::debugger) fn hides(
        &self,
        frame: Option<FrameId>,
        row: &VariableRow,
    ) -> bool {
        if row.scope.is_none() {
            return false;
        }
        let scopes = frame.and_then(|frame| self.frames.get(&frame));
        let mut scopes = scopes.into_iter().flatten();
        let answer = scopes
            .find(|(path, _)| *path == row.path)
            .and_then(|(_, scope)| self.answered.get(scope));
        answer
            .copied()
            .unwrap_or_else(|| self.last.contains(&row.path))
    }
}

/// The rows' own paths: a name and which of its namesakes it is.
fn paths(scopes: &[Scope]) -> Vec<(VariablePath, flux_dap::VariablesRef)> {
    let mut names: HashMap<&str, usize> = HashMap::new();
    let path = |scope: &'_ Scope, nth| VariablePath(vec![(scope.name.clone(), nth)]);
    scopes
        .iter()
        .map(|scope| {
            let nth = names.entry(&scope.name).or_default();
            *nth += 1;
            (path(scope, *nth - 1), scope.variables)
        })
        .collect()
}

use super::super::{Tree, VariablePath, VariableRow};
use crate::api::*;
use std::collections::HashMap;

impl Tree {
    pub(in crate::model::state) fn page(
        &mut self,
        of: VariablesRef,
        page: Option<(usize, usize)>,
        result: Result<Vec<Variable>, String>,
    ) {
        self.waiting.remove(&of);
        match result {
            Ok(items) => {
                let values = self.values.entry(of).or_default();
                let (from, count) = page.unwrap_or_default();
                if from > values.len() {
                    return;
                }
                values.truncate(from);
                if page.is_none() || items.len() < count {
                    self.finished.insert(of);
                }
                values.extend(items);
                self.errors.remove(&of);
            }
            Err(err) => {
                self.errors.insert(of, err);
            }
        }
    }
    pub(in crate::model::state) fn rebuild(
        &mut self,
        open: &HashMap<VariablePath, bool>,
        commands: &mut Vec<DebugCommand>,
    ) {
        let Some(scopes) = &self.scopes else { return };
        let mut rows = vec![];
        let mut names = HashMap::new();
        for scope in scopes {
            let path = child(&VariablePath::default(), &scope.name, &mut names);
            let expanded = open.get(&path).copied().unwrap_or(!scope.costly);
            rows.push(VariableRow {
                path: path.clone(),
                name: scope.name.clone(),
                scope: Some(scope.kind),
                variable: None,
                expanded,
                changed: false,
                stale: false,
                more: None,
                error: self.errors.get(&scope.variables).cloned(),
                reference: Some(scope.variables),
            });
        }
        self.render(rows, commands, open)
    }

    pub(in crate::model::state) fn render(
        &mut self,
        mut rows: Vec<VariableRow>,
        commands: &mut Vec<DebugCommand>,
        open: &HashMap<VariablePath, bool>,
    ) {
        let mut waiting = vec![];
        let previous: HashMap<_, _> = self.previous.iter().map(|row| (&row.path, row)).collect();
        for (index, row) in rows.iter_mut().enumerate() {
            if let Some(reference) = row.reference {
                row.error = self.errors.get(&reference).cloned();
                row.expanded = open.get(&row.path).copied().unwrap_or(row.expanded);
                if row.expanded {
                    waiting.push((
                        row.path.clone(),
                        reference,
                        row.variable.as_ref().and_then(|v| v.indexed),
                        index + 1,
                    ))
                }
            }
        }
        // Insert descendants after their parent, starting at the last sibling.
        while let Some((path, of, indexed, at)) = waiting.pop() {
            if self.errors.contains_key(&of) && !self.values.contains_key(&of) {
                continue;
            }
            let Some(values) = self.values.get(&of) else {
                if !rows[at - 1].stale && self.waiting.insert(of) {
                    commands.push(DebugCommand::Variables {
                        of,
                        page: indexed.map(|_| (0, 100)),
                    })
                }
                let stale = self
                    .previous
                    .iter()
                    .filter(|row| {
                        row.path.0.len() > path.0.len() && row.path.0.starts_with(&path.0)
                    })
                    .cloned();
                rows.splice(at..at, stale);
                continue;
            };
            let mut children = Vec::new();
            let mut names = HashMap::new();
            for value in values {
                let key = child(&path, &value.name, &mut names);
                let changed = previous
                    .get(&key)
                    .and_then(|row| row.variable.as_ref())
                    .is_some_and(|old| old.value != value.value);
                let expanded = open.get(&key).copied().unwrap_or(false) && value.children.is_some();
                let error = value.children.and_then(|id| self.errors.get(&id).cloned());
                children.push(VariableRow {
                    path: key.clone(),
                    name: value.name.clone(),
                    scope: None,
                    variable: Some(value.clone()),
                    expanded,
                    changed,
                    stale: false,
                    error,
                    more: None,
                    reference: value.children,
                });
                if expanded && let Some(reference) = value.children {
                    waiting.push((key, reference, value.indexed, at + children.len()))
                }
            }
            if indexed.is_some_and(|n| values.len() < n) && !self.finished.contains(&of) {
                let mut more = path.clone();
                more.0.push((String::new(), usize::MAX));
                children.push(VariableRow {
                    path: more,
                    name: String::new(),
                    scope: None,
                    variable: None,
                    expanded: false,
                    changed: false,
                    stale: false,
                    error: None,
                    more: Some(values.len()),
                    reference: Some(of),
                })
            }
            rows.splice(at..at, children);
        }
        self.rows = rows;
    }
}
fn child(parent: &VariablePath, name: &str, names: &mut HashMap<String, usize>) -> VariablePath {
    let mut path = parent.clone();
    let n = names.entry(name.into()).or_default();
    path.0.push((name.into(), *n));
    *n += 1;
    path
}

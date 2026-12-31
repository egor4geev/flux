use super::super::{Console, DebugState, Tree, VariablePath, VariableRow, Watch};
use super::console::reason;
use crate::api::*;
use std::collections::hash_map::Entry;

impl DebugState {
    /// Applies one ordered batch and returns commands to send in order.
    pub fn apply(&mut self, events: Vec<DebugEvent>) -> Vec<DebugCommand> {
        let mut commands = Vec::new();
        let mut dirty = false;
        for event in events {
            match event {
                DebugEvent::Status(status) => {
                    self.transition(&status, &mut commands);
                    self.status = Some(status)
                }
                DebugEvent::Capabilities(caps) => self.caps = caps,
                DebugEvent::Breakpoint { id, answer } => {
                    self.answers.insert(id, answer);
                }
                DebugEvent::Output(output) => self.append(output, None),
                DebugEvent::Threads(threads) => self.update_threads(threads),
                DebugEvent::Frames {
                    thread,
                    from,
                    frames,
                    total,
                } => self.stack(thread, from, frames, total, &mut commands),
                DebugEvent::Scopes { frame, scopes } => {
                    if let Some(tree) = self.trees.get_mut(&frame) {
                        for s in &scopes {
                            self.owners.insert(s.variables, frame);
                        }
                        tree.scopes = Some(scopes);
                        dirty |= self.frame == Some(frame)
                    }
                }
                DebugEvent::Variables {
                    of,
                    page,
                    variables,
                } => {
                    if let Some(&id) = self.owners.get(&of)
                        && let Some(tree) = self.trees.get_mut(&id)
                    {
                        if let Ok(items) = &variables {
                            for child in items.iter().filter_map(|v| v.children) {
                                self.owners.insert(child, id);
                            }
                        }
                        tree.page(of, page, variables);
                        dirty |= self.frame == Some(id)
                    } else {
                        self.object_page(of, page, variables, &mut commands)
                    }
                }
                DebugEvent::Evaluated { request, result } => {
                    self.evaluated(request, result, &mut commands)
                }
            }
        }
        if self.thread.is_none()
            && self.status() == &DebugStatus::Paused
            && self.threads.iter().any(|t| t.stop.is_some())
        {
            self.transition(&DebugStatus::Paused, &mut commands);
        }
        if dirty {
            self.rebuild(&mut commands)
        }
        commands
    }

    fn stack(
        &mut self,
        thread: ThreadId,
        from: usize,
        frames: Vec<StackFrame>,
        total: Option<usize>,
        commands: &mut Vec<DebugCommand>,
    ) {
        let stack = self.stacks.entry(thread).or_default();
        if from > stack.len() {
            return;
        }
        let refreshing = from == 0 && !stack.is_empty() && self.thread == Some(thread);
        if from == 0 && !stack.is_empty() {
            if self.thread == Some(thread) {
                self.remember()
            }
            self.evict(thread)
        }
        let stack = self.stacks.entry(thread).or_default();
        stack.truncate(from);
        let count = frames.len();
        stack.extend(frames);
        if total.map_or(count >= 20, |n| n > stack.len()) && count > 0 {
            self.more.insert(thread);
        } else {
            self.more.remove(&thread);
        }
        if from == 0
            && self.status() == &DebugStatus::Paused
            && (self.thread == Some(thread) || self.thread.is_none())
        {
            if refreshing
                && let Some((_, depth, name, _)) = &self.identity
                && let Some(frame) = self.frames(thread).get(*depth)
                && frame.name == *name
            {
                commands.extend(self.select_frame(frame.id))
            } else {
                self.choose(thread, commands)
            }
        }
    }

    fn transition(&mut self, status: &DebugStatus, commands: &mut Vec<DebugCommand>) {
        match status {
            DebugStatus::Paused => {
                let selected = self
                    .thread
                    .filter(|id| self.threads.iter().any(|t| t.id == *id && t.stop.is_some()))
                    .or(self.focus.take())
                    .or_else(|| self.threads.iter().find(|t| t.stop.is_some()).map(|t| t.id));
                if let Some(id) = selected {
                    self.choose(id, commands);
                    if !self.stacks.contains_key(&id)
                        && self.threads.iter().any(|t| {
                            t.id == id
                                && t.stop
                                    .as_ref()
                                    .is_some_and(|s| s.reason == StopReason::WithOthers)
                        })
                    {
                        commands.push(DebugCommand::Frames {
                            thread: id,
                            from: 0,
                        })
                    }
                }
            }
            DebugStatus::Running | DebugStatus::Ended { .. } | DebugStatus::Failed(_) => {
                self.remember();
                self.expire_objects();
                self.thread = None;
                self.focus = None;
                self.stacks.clear();
                self.more.clear();
                self.trees.clear();
                self.owners.clear();
                self.requests.retain(|_, r| r.is_none());
                for t in &mut self.threads {
                    t.stop = None
                }
            }
            _ => {}
        }
    }
    fn update_threads(&mut self, threads: Vec<DebugThread>) {
        let waiting = self.thread.is_some_and(|id| {
            threads.iter().any(|t| t.id == id && t.stop.is_none())
                || self.threads.iter().any(|t| t.id == id && t.stop.is_none())
        });
        let interrupt = threads
            .iter()
            .find(|t| {
                waiting
                    && primary(t)
                    && t.stop
                        .as_ref()
                        .is_some_and(|s| s.reason != StopReason::Step)
                    && !self
                        .threads
                        .iter()
                        .any(|old| old.id == t.id && primary(old))
            })
            .map(|t| t.id);
        let mut resumed = false;
        for old in std::mem::take(&mut self.threads) {
            let new = threads.iter().find(|t| t.id == old.id);
            if new.is_none_or(|t| t.stop.is_none()) {
                resumed |= old.stop.is_some();
                if self.thread == Some(old.id) {
                    // Keep the thread, but never its expired frame, between a
                    // step's continued event and the next pause.
                    if old.stop.is_some() {
                        self.remember();
                    }
                    if new.is_none() {
                        self.thread = None
                    }
                }
                self.evict(old.id)
            } else if old.stop.is_none() && new.is_some_and(primary) {
                self.focus = Some(old.id)
            }
        }
        if self.focus.is_none() && self.thread.is_none() {
            self.focus = threads.iter().find(|t| primary(t)).map(|t| t.id)
        }
        if let Some(t) = threads
            .iter()
            .find(|t| primary(t) && !self.stacks.contains_key(&t.id) && Some(t.id) != self.thread)
        {
            self.focus = Some(t.id)
        }
        if interrupt.is_some()
            && self
                .thread
                .is_some_and(|id| threads.iter().any(|t| t.id == id && !primary(t)))
        {
            self.thread = None;
            self.focus = interrupt
        }
        self.focus = self
            .focus
            .filter(|id| threads.iter().any(|t| t.id == *id && t.stop.is_some()));
        self.threads = threads;
        if resumed {
            self.freeze_console()
        }
    }

    fn remember(&mut self) {
        if let Some(frame) = self.frame.take()
            && let Some(tree) = self.trees.get_mut(&frame)
        {
            self.stale = std::mem::take(&mut tree.rows);
            for row in &mut self.stale {
                row.stale = true;
                row.changed = false;
            }
        }
        if self.watch_tree.rows.is_empty() {
            return;
        }
        let mut previous = std::mem::take(&mut self.watch_tree.rows);
        for row in &mut previous {
            row.stale = true;
            row.changed = false;
        }
        self.watch_tree = Tree {
            previous,
            ..Default::default()
        };
        for watch in &mut self.watches {
            watch.stale = true
        }
    }
    fn evict(&mut self, thread: ThreadId) {
        if let Some(frames) = self.stacks.remove(&thread) {
            for f in frames {
                self.trees.remove(&f.id);
            }
            self.owners.retain(|_, f| self.trees.contains_key(f));
            self.requests
                .retain(|_, r| r.as_ref().is_none_or(|(f, _)| self.trees.contains_key(f)));
        }
        self.more.remove(&thread);
    }
    fn choose(&mut self, id: ThreadId, commands: &mut Vec<DebugCommand>) {
        if self.thread != Some(id) {
            self.thread = Some(id);
            self.frame = None
        }
        if self.frame.is_some() {
            return;
        }
        let stack = self.frames(id);
        if let Some(first) = stack.iter().find(|f| !f.label) {
            let frame = if first.library && first.place.is_none() {
                stack
                    .iter()
                    .find(|f| !f.label && !f.library && f.place.is_some())
                    .unwrap_or(first)
            } else {
                first
            };
            commands.extend(self.select_frame(frame.id))
        }
    }

    /// Most recent session status.
    pub fn status(&self) -> &DebugStatus {
        self.status
            .as_ref()
            .unwrap_or(&DebugStatus::Starting(StartStep::Connecting))
    }
    /// Capabilities advertised by the root adapter.
    pub fn capabilities(&self) -> &Capabilities {
        &self.caps
    }
    /// All live threads, across all processes.
    pub fn threads(&self) -> &[DebugThread] {
        &self.threads
    }
    /// Loaded stack prefix, in call order.
    pub fn frames(&self, thread: ThreadId) -> &[StackFrame] {
        self.stacks
            .get(&thread)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    /// Whether another page may be available.
    pub fn has_more_frames(&self, thread: ThreadId) -> bool {
        self.more.contains(&thread)
    }
    /// Thread currently being inspected.
    pub fn selected_thread(&self) -> Option<ThreadId> {
        self.thread
    }
    /// Frame currently being inspected.
    pub fn selected_frame(&self) -> Option<&StackFrame> {
        self.frames(self.thread?)
            .iter()
            .find(|f| Some(f.id) == self.frame)
    }
    /// Selected source location and whether it is the top frame.
    pub fn execution(&self) -> Option<(&Place, bool)> {
        let frame = self.selected_frame()?;
        Some((
            frame.place.as_ref()?,
            self.frames(self.thread?).first()?.id == frame.id,
        ))
    }
    /// Selects a paused thread and fetches its stack on first use.
    pub fn select_thread(&mut self, thread: ThreadId) -> Vec<DebugCommand> {
        let mut out = vec![];
        if self
            .threads
            .iter()
            .any(|t| t.id == thread && t.stop.is_some())
        {
            self.choose(thread, &mut out);
            if !self.stacks.contains_key(&thread) {
                out.push(DebugCommand::Frames { thread, from: 0 })
            }
        }
        out
    }
    /// Selects a frame and loads its scopes and watches once per stop.
    pub fn select_frame(&mut self, frame: FrameId) -> Vec<DebugCommand> {
        let mut out = vec![];
        let Some((&thread, stack)) = self
            .stacks
            .iter()
            .find(|(_, s)| s.iter().any(|f| f.id == frame && !f.label))
        else {
            return out;
        };
        let Some((depth, item)) = stack.iter().enumerate().find(|(_, f)| f.id == frame) else {
            return out;
        };
        let identity = (
            thread,
            depth,
            item.name.clone(),
            item.place.as_ref().map(|p| p.path.clone()),
        );
        let same = self.identity.as_ref() == Some(&identity);
        if !same {
            self.stale.clear()
        }
        self.identity = Some(identity);
        self.thread = Some(thread);
        self.frame = Some(frame);
        if let Entry::Vacant(entry) = self.trees.entry(frame) {
            let rows = std::mem::take(&mut self.stale);
            entry.insert(Tree {
                previous: rows.clone(),
                rows,
                ..Tree::default()
            });
            out.push(DebugCommand::Scopes(frame));
        } else {
            self.rebuild(&mut out)
        }
        self.refresh_watches(same, &mut out);
        out
    }
    /// Flattened scope and variable tree, including stale rows during a step.
    pub fn variables(&self) -> &[VariableRow] {
        self.frame
            .and_then(|id| self.trees.get(&id))
            .map(|t| t.rows.as_slice())
            .unwrap_or(&self.stale)
    }
    fn rebuild(&mut self, commands: &mut Vec<DebugCommand>) {
        if let Some(id) = self.frame
            && let Some(tree) = self.trees.get_mut(&id)
        {
            tree.rebuild(&self.open, commands)
        }
    }
    /// Toggles a node or requests the next hundred indexed children.
    pub fn toggle(&mut self, path: &VariablePath) -> Vec<DebugCommand> {
        let mut out = vec![];
        if self.toggle_object(path, &mut out) {
            return out;
        }
        if let Some(frame) = self.frame
            && let Some(tree) = self.trees.get_mut(&frame)
            && let Some(row) = tree.rows.iter().find(|r| &r.path == path && !r.stale)
            && let Some(of) = row.reference
        {
            if let Some(offset) = row.more {
                if tree.waiting.insert(of) {
                    out.push(DebugCommand::Variables {
                        of,
                        page: Some((offset, 100)),
                    })
                }
            } else {
                self.open.insert(path.clone(), !row.expanded);
                tree.errors.remove(&of);
                self.rebuild(&mut out)
            }
        }
        out
    }
    /// Watches in user-defined order.
    pub fn watches(&self) -> &[Watch] {
        &self.watches
    }
    /// Replaces all watched expressions.
    pub fn set_watches(&mut self, expressions: Vec<String>) -> Vec<DebugCommand> {
        self.watches = expressions
            .into_iter()
            .map(|expression| Watch {
                expression,
                result: None,
                stale: false,
            })
            .collect();
        let mut out = vec![];
        self.refresh_watches(false, &mut out);
        out
    }
    /// Adds an expression and evaluates it if currently paused.
    pub fn add_watch(&mut self, expression: impl Into<String>) -> Vec<DebugCommand> {
        self.watches.push(Watch {
            expression: expression.into(),
            result: None,
            stale: false,
        });
        let mut out = vec![];
        self.refresh_watches(true, &mut out);
        out
    }
    /// Removes one watch by its position.
    pub fn remove_watch(&mut self, index: usize) -> Vec<DebugCommand> {
        if index < self.watches.len() {
            self.watches.remove(index);
        }
        let mut out = vec![];
        self.render_watches(&mut out);
        out
    }

    fn refresh_watches(&mut self, same: bool, out: &mut Vec<DebugCommand>) {
        let Some(frame) = self.frame else {
            self.render_watches(out);
            return;
        };
        for watch in &mut self.watches {
            let expression = watch.expression.clone();
            let value = self
                .trees
                .get(&frame)
                .and_then(|tree| tree.watches.get(&expression))
                .cloned();
            if value.is_some() {
                watch.result = value;
                watch.stale = false;
                continue;
            }
            if !same {
                watch.result = None
            }
            watch.stale = watch.result.is_some();
            let key = Some((frame, expression.clone()));
            if self.requests.values().any(|r| r == &key) {
                continue;
            }
            self.next += 1;
            self.requests.insert(self.next, key);
            out.push(DebugCommand::Evaluate {
                request: self.next,
                expression,
                frame: Some(frame),
                context: EvaluateContext::Watch,
            });
        }
        self.render_watches(out)
    }
    fn evaluated(
        &mut self,
        request: u64,
        result: Result<Evaluation, String>,
        out: &mut Vec<DebugCommand>,
    ) {
        match self.requests.remove(&request) {
            Some(Some((id, expr))) => {
                if let Some(tree) = self.trees.get_mut(&id) {
                    tree.watches.insert(expr.clone(), result.clone());
                }
                if self.frame == Some(id) {
                    for w in self.watches.iter_mut().filter(|w| w.expression == expr) {
                        w.result = Some(result.clone());
                        w.stale = false
                    }
                    self.render_watches(out);
                }
            }
            Some(None) => {
                let frame = self.repl.remove(&request);
                match result {
                    Ok(value) => {
                        self.console.partial = false;
                        self.append(
                            DebugOutput {
                                kind: OutputKind::Console,
                                text: format!("{}\n", value.value),
                                place: None,
                                children: value.children,
                            },
                            value.indexed,
                        );
                        if let Some(id) = frame
                            && self.frame == Some(id)
                        {
                            self.refresh_after_repl(id, out)
                        }
                    }
                    Err(text) => self.console.result(&reason(&text), true),
                }
            }
            None => {}
        }
    }
    /// Evaluates an expression in `frame`, whichever is selected, in sight of the console: the number
    /// of the request and the command. Not as a console entry: those may be commands of the debugger
    /// itself.
    pub fn evaluate_in(&mut self, frame: FrameId, expression: &str) -> (u64, DebugCommand) {
        self.console.result(&format!("> {expression}"), false);
        self.next += 1;
        self.requests.insert(self.next, None);
        // It may have changed the values in sight.
        self.repl.insert(self.next, frame);
        let command = DebugCommand::Evaluate {
            request: self.next,
            expression: expression.into(),
            frame: Some(frame),
            context: EvaluateContext::Watch,
        };
        (self.next, command)
    }
    /// Evaluates a console entry in the selected frame.
    pub fn evaluate(&mut self, expression: &str) -> Vec<DebugCommand> {
        self.console.result(&format!("> {expression}"), false);
        self.next += 1;
        self.requests.insert(self.next, None);
        if let Some(id) = self.frame {
            self.repl.insert(self.next, id);
        }
        vec![DebugCommand::Evaluate {
            request: self.next,
            expression: expression.into(),
            frame: self.frame,
            context: EvaluateContext::Console,
        }]
    }
    /// Output and console evaluations in arrival order.
    pub fn console(&self) -> &Console {
        &self.console
    }
    /// Clears the transcript without resetting its line numbers.
    pub fn clear_console(&mut self) {
        self.objects.clear();
        self.open.retain(|p, _| {
            !p.0.first()
                .is_some_and(|(kind, n)| kind == "console" && *n == usize::MAX)
        });
        self.console.clear()
    }
    /// Latest merged adapter answer for a breakpoint.
    pub fn answer(&self, id: BreakpointId) -> Option<&BreakpointAnswer> {
        self.answers.get(&id)
    }
    /// Watch expressions and their visible descendants in display order.
    pub fn watch_rows(&self) -> &[VariableRow] {
        &self.watch_tree.rows
    }

    /// Visible object tree for one console line. Resumed objects are read-only snapshots.
    pub fn console_rows(&self, number: u64) -> &[VariableRow] {
        self.objects
            .get(&number)
            .map_or(&[], |tree| tree.rows.as_slice())
    }

    fn render_watches(&mut self, out: &mut Vec<DebugCommand>) {
        let rows = self
            .watches
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let mut row = object_row(
                    VariablePath(vec![
                        ("watch".into(), usize::MAX),
                        (w.expression.clone(), i),
                    ]),
                    w.expression.clone(),
                    w.result.as_ref(),
                );
                row.stale = w.stale;
                row
            })
            .collect::<Vec<_>>();
        self.watch_tree.roots = rows.clone();
        self.watch_tree.render(rows, out, &self.open)
    }

    fn append(&mut self, mut out: DebugOutput, indexed: Option<usize>) {
        let children = out.children;
        if children.is_some() && out.text.is_empty() {
            out.text.push('\n')
        }
        self.console.append(out);
        if !self.objects.is_empty()
            && let Some(first) = self.console.lines.front()
        {
            while self
                .objects
                .first_key_value()
                .is_some_and(|(key, _)| *key < first.number)
            {
                if let Some((_, tree)) = self.objects.pop_first() {
                    for row in tree.rows {
                        self.open.remove(&row.path);
                    }
                }
            }
        }
        if let Some(id) = children
            && let Some(last) = self.console.lines.back_mut()
        {
            last.children = Some(id);
            let name = last.text.clone();
            let value = Ok(Evaluation {
                value: name.clone(),
                type_name: None,
                children: Some(id),
                indexed,
            });
            let path = VariablePath(vec![
                ("console".into(), usize::MAX),
                (last.number.to_string(), 0),
            ]);
            let row = object_row(path, name, Some(&value));
            self.objects.insert(
                last.number,
                Tree {
                    roots: vec![row.clone()],
                    rows: vec![row],
                    ..Tree::default()
                },
            );
        }
    }

    fn expire_objects(&mut self) {
        self.freeze_console();
        self.render_watches(&mut vec![]);
    }

    fn freeze_console(&mut self) {
        for tree in self.objects.values_mut() {
            for row in &mut tree.rows {
                row.stale = true;
                row.reference = None;
            }
            tree.values.clear();
            tree.waiting.clear();
        }
    }

    fn toggle_object(&mut self, path: &VariablePath, out: &mut Vec<DebugCommand>) -> bool {
        let Some((kind, index)) = path.0.first() else {
            return false;
        };
        if *index != usize::MAX {
            return false;
        }
        if self.status() != &DebugStatus::Paused {
            return true;
        }
        let tree = if kind == "watch" {
            &mut self.watch_tree
        } else if let Some(number) = path
            .0
            .get(1)
            .and_then(|(number, _)| number.parse::<u64>().ok())
            && let Some(tree) = self.objects.get_mut(&number)
        {
            tree
        } else {
            return true;
        };
        if let Some(row) = tree.rows.iter().find(|r| &r.path == path && !r.stale)
            && let Some(of) = row.reference
        {
            if let Some(offset) = row.more {
                if tree.waiting.insert(of) {
                    out.push(DebugCommand::Variables {
                        of,
                        page: Some((offset, 100)),
                    })
                }
            } else {
                self.open.insert(path.clone(), !row.expanded);
                tree.errors.remove(&of);
                tree.render(tree.roots.clone(), out, &self.open);
            }
        }
        true
    }

    fn object_page(
        &mut self,
        of: VariablesRef,
        page: Option<(usize, usize)>,
        variables: Result<Vec<Variable>, String>,
        out: &mut Vec<DebugCommand>,
    ) {
        if let Some(tree) = std::iter::once(&mut self.watch_tree)
            .chain(self.objects.values_mut())
            .find(|t| t.waiting.contains(&of))
        {
            tree.page(of, page, variables);
            tree.render(tree.roots.clone(), out, &self.open);
        }
    }

    fn refresh_after_repl(&mut self, id: FrameId, out: &mut Vec<DebugCommand>) {
        self.remember();
        self.trees.remove(&id);
        self.owners.retain(|_, f| *f != id);
        self.requests
            .retain(|_, r| r.as_ref().is_none_or(|(frame, _)| *frame != id));
        out.extend(self.select_frame(id))
    }
}
fn object_row(
    path: VariablePath,
    name: String,
    result: Option<&Result<Evaluation, String>>,
) -> VariableRow {
    let variable = result.and_then(|r| r.as_ref().ok()).map(|value| Variable {
        name: name.clone(),
        value: value.value.clone(),
        type_name: value.type_name.clone(),
        children: value.children,
        indexed: value.indexed,
        expression: Some(name.clone()),
        lazy: false,
        internal: false,
    });
    let reference = variable.as_ref().and_then(|v| v.children);
    let error = result.and_then(|r| r.as_ref().err()).cloned();
    VariableRow {
        path,
        name,
        scope: None,
        variable,
        expanded: false,
        changed: false,
        stale: false,
        error,
        more: None,
        reference,
    }
}
fn primary(t: &DebugThread) -> bool {
    t.stop
        .as_ref()
        .is_some_and(|s| s.reason != StopReason::WithOthers)
}

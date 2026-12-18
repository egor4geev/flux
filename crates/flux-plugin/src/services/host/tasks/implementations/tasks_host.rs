//! The `tasks` interface (API 0.6): tasks between plugins.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use crate::api::events::Event;
use crate::api::tasks::{self as wit, Query, Task, TaskQuery, TaskRun, TaskStarted};
use crate::runtime::State;
use crate::services::host::tasks::{IDS, Pending, answering, queries, runs, source_name};
use crate::services::host::window::missing;

/// How long `find` waits for the sources.
const FIND_TIMEOUT: Duration = Duration::from_secs(10);

impl wit::Host for State {
    fn find(&mut self, query: Query) -> Result<Vec<Task>, String> {
        let host = &mut self.host;
        if !host.entry.manifest.permissions.tasks {
            return Err(missing("ask for the user's tasks", "tasks = true"));
        }
        if matches!(query, Query::Run(_)) {
            return Err("tasks.find: an action runs with tasks.run".into());
        }
        let asker = host.task_source.as_ref().map(|source| source.token);
        let sources = answering(asker);
        if sources.is_empty() {
            return Err("No plugin gives tasks".into());
        }
        let id = IDS.fetch_add(1, Ordering::Relaxed);
        let (answers, received) = mpsc::channel();
        let mut asked = Vec::new();
        {
            let mut queries = queries().lock().unwrap();
            for (plugin, events) in &sources {
                let event = Event::TaskQuery(TaskQuery {
                    id,
                    query: query.clone(),
                });
                if events.send(event) {
                    asked.push(plugin.clone());
                }
            }
            queries.insert(
                id,
                Pending {
                    waiting: asked.clone(),
                    answers,
                },
            );
        }
        let started = Instant::now();
        let deadline = started + FIND_TIMEOUT;
        let mut got: HashMap<Arc<str>, Result<Vec<Task>, String>> = HashMap::new();
        while got.len() < asked.len() {
            let left = deadline.saturating_duration_since(Instant::now());
            match received.recv_timeout(left) {
                Ok((plugin, tasks)) => {
                    got.insert(plugin, tasks);
                }
                Err(_) => break,
            }
        }
        queries().lock().unwrap().remove(&id);
        host.waited += started.elapsed();
        // In the sources' order, each marked with its source; the failures only when no source
        // gave anything.
        let mut tasks = Vec::new();
        let mut errors = Vec::new();
        let mut answered = false;
        for plugin in &asked {
            match got.remove(plugin) {
                Some(Ok(found)) => {
                    answered = true;
                    tasks.extend(found.into_iter().map(|mut task| {
                        task.source = plugin.to_string();
                        task
                    }));
                }
                Some(Err(error)) => errors.push((plugin.clone(), error)),
                None => {}
            }
        }
        if answered {
            return Ok(tasks);
        }
        // One source's sentence goes to the user as it is; several are told apart by their plugin.
        match errors.as_slice() {
            [] => Err("No plugin with tasks answered in 10 seconds".into()),
            [(_, error)] => Err(error.clone()),
            errors => Err(errors
                .iter()
                .map(|(plugin, error)| format!("{plugin}: {error}"))
                .collect::<Vec<_>>()
                .join("; ")),
        }
    }

    fn respond(&mut self, id: u64, tasks: Result<Vec<Task>, String>) {
        let host = &self.host;
        let mut queries = queries().lock().unwrap();
        let waiting = queries.get_mut(&id).and_then(|query| {
            let at = query
                .waiting
                .iter()
                .position(|plugin| **plugin == *host.id)?;
            query.waiting.remove(at);
            Some(query.answers.clone())
        });
        drop(queries);
        match waiting {
            Some(answers) => {
                let _ = answers.send((host.id.clone(), tasks));
            }
            None if runs().lock().unwrap().contains_key(&id) => host.warn(&format!(
                "tasks.respond: the query {id} is a run — answer it with tasks.started"
            )),
            None => host.warn(&format!("tasks.respond: the query {id} is gone")),
        }
    }

    fn run(&mut self, run: TaskRun) -> Result<TaskStarted, String> {
        let host = &mut self.host;
        if !host.entry.manifest.permissions.tasks {
            return Err(missing("run actions on the user's tasks", "tasks = true"));
        }
        if run.source.is_empty() {
            return Err("The task has no source: take it from tasks.find".into());
        }
        let Some(name) = source_name(&run.source) else {
            return Err(format!("No plugin {} gives tasks", run.source));
        };
        let started = Instant::now();
        let result = host.run_action(run, &name);
        host.waited += started.elapsed();
        result
    }

    fn started(&mut self, id: u64, result: Result<TaskStarted, String>) {
        let host = &self.host;
        let mut runs = runs().lock().unwrap();
        let mine = runs
            .get(&id)
            .map(|run| *run.plugin == *host.id)
            .unwrap_or(false);
        let pending = if mine { runs.remove(&id) } else { None };
        let known = runs.contains_key(&id);
        drop(runs);
        match pending {
            Some(run) => {
                let _ = run.answer.send(result);
            }
            None if known => host.warn(&format!(
                "tasks.started: the run {id} was asked of another plugin"
            )),
            None => host.warn(&format!("tasks.started: the run {id} is gone")),
        }
    }
}

//! Only explicit step names and states survive restart. A report never grants a capability.
use super::{chat_boards, history};
use crate::model::history::key;
use crate::model::progress::{ProgressOverride, ProgressStep, StepState, StripKind};
use flux_base::i18n::tr;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

type Report = (Option<String>, Vec<(String, StepState)>);
type Saved = (u8, String, String, String, Report);
static PENDING: Mutex<BTreeMap<PathBuf, Option<Saved>>> = Mutex::new(BTreeMap::new());

/// The file of the chat with its last report; what else is kept of it lies next to it.
pub(super) fn path(project: &str, agent: &str, id: &str) -> Option<PathBuf> {
    if id.is_empty() || agent.is_empty() {
        return None;
    }
    Some(
        chat_boards::file_path(&history::chat_boards_dir()?, project, agent, id)
            .with_extension("steps"),
    )
}

fn report(data: &ProgressOverride) -> Option<Report> {
    let steps = data.steps.as_ref()?;
    if steps.is_empty() || steps.len() > 50 {
        return None;
    }
    Some((
        data.title.clone(),
        steps.iter().map(|s| (s.name.clone(), s.state)).collect(),
    ))
}

fn restored((title, steps): Report) -> Option<ProgressOverride> {
    if steps.is_empty()
        || steps.len() > 50
        || title.as_ref().is_some_and(|s| s.len() > 512)
        || steps
            .iter()
            .any(|(s, _)| s.trim().is_empty() || s.len() > 512)
    {
        return None;
    }
    let done = steps.iter().all(|(_, state)| *state == StepState::Done);
    let stopped = steps
        .iter()
        .any(|(_, s)| matches!(s, StepState::Run | StepState::Stop));
    let text = if done {
        tr("All steps done")
    } else if stopped {
        tr("Interrupted")
    } else {
        tr("Last progress report")
    };
    let steps = steps
        .into_iter()
        .map(|(name, state)| ProgressStep {
            name,
            state: if state == StepState::Run {
                StepState::Stop
            } else {
                state
            },
            note: None,
            agent: None,
            target: None,
        })
        .collect();
    Some(ProgressOverride {
        title,
        steps: Some(steps),
        text: Some(text.into()),
        kind: Some(if done {
            StripKind::Done
        } else {
            StripKind::Calm
        }),
        ..Default::default()
    })
}

pub(crate) fn load(cwd: &Path, agent: &str, id: &str) -> Option<ProgressOverride> {
    let project = key(cwd);
    let file = path(&project, agent, id)?;
    let queued = PENDING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&file)
        .cloned();
    let (version, p, a, s, data): Saved = match queued {
        Some(report) => report?,
        None => {
            if fs::metadata(&file).ok()?.len() > 196608 {
                return None;
            }
            serde_json::from_slice(&fs::read(file).ok()?).ok()?
        }
    };
    if version != 1 || p != project || a != agent || s != id {
        return None;
    }
    restored(data)
}

pub(crate) fn queue(cwd: &Path, agent: &str, id: &str, data: Option<&ProgressOverride>) -> bool {
    let project = key(cwd);
    let Some(file) = path(&project, agent, id) else {
        return false;
    };
    let saved = data
        .and_then(report)
        .map(|d| (1, project, agent.into(), id.into(), d));
    PENDING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(file, saved);
    true
}

pub(super) fn forget(cwd: &Path, agent: &str, id: &str) {
    super::chat_taint::queue(cwd, agent, id, None);
    if queue(cwd, agent, id, None) {
        flush();
        super::chat_taint::flush();
    }
}

pub(crate) fn flush() {
    static WRITER: Mutex<()> = Mutex::new(());
    let _writer = WRITER.lock().unwrap_or_else(|e| e.into_inner());
    drain(&PENDING);
}

/// Writes the files of a queue, or removes those that have nothing; one at a time, the newest state
/// of each.
pub(super) fn drain<T: Clone + PartialEq + serde::Serialize>(
    queue: &Mutex<BTreeMap<PathBuf, Option<T>>>,
) {
    loop {
        let Some((file, saved)) = queue
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .first_key_value()
            .map(|(k, v)| (k.clone(), v.clone()))
        else {
            return;
        };
        if let Some(data) = &saved {
            if let Ok(text) = serde_json::to_string(&data) {
                let _ = history::write(&file, &text);
            }
        } else {
            let _ = fs::remove_file(&file);
        }
        let mut pending = queue.lock().unwrap_or_else(|e| e.into_inner());
        if pending.get(&file) == Some(&saved) {
            pending.remove(&file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_does_not_resume_or_replay() {
        let data = restored((
            Some("Build".into()),
            vec![
                ("A".into(), StepState::Done),
                ("B".into(), StepState::Run),
                ("C".into(), StepState::Next),
            ],
        ))
        .unwrap();
        assert_eq!(data.kind, Some(StripKind::Calm));
        assert!(data.question.is_none() && data.actions.is_empty() && data.updated_at.is_none());
        let (title, steps) = report(&data).unwrap();
        assert_eq!(title.as_deref(), Some("Build"));
        assert_eq!(steps[0].1, StepState::Done);
        assert_eq!(steps[1].1, StepState::Stop);
        assert_eq!(steps[2].1, StepState::Next);
        assert!(restored((None, vec![("x".into(), StepState::Next); 51])).is_none());
        assert_eq!(
            restored((None, vec![("A".into(), StepState::Done)]))
                .unwrap()
                .kind,
            Some(StripKind::Done)
        );
    }
}

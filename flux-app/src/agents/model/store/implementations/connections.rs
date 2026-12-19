use std::sync::Arc;

use flux_agent::AgentFactory;
use gpui::App;

use crate::agents::history::OpenSessions;
use crate::agents::model::store::ReadyAgents;

/// Notes whether `agent_id` is ready for [`connected_factories`] (observers hear only a change).
pub(in crate::agents::model::store) fn note_ready(agent_id: &str, ready: bool, cx: &mut App) {
    let known = cx
        .try_global::<ReadyAgents>()
        .is_some_and(|agents| agents.0.contains(agent_id));
    if known == ready {
        return;
    }
    let mut agents = cx
        .try_global::<ReadyAgents>()
        .map(|agents| agents.0.clone())
        .unwrap_or_default();
    if ready {
        agents.insert(agent_id.to_string());
    } else {
        agents.remove(agent_id);
    }
    cx.set_global(ReadyAgents(agents));
}

/// The agents a new session can go to: turned on in Settings → Agents and ready. A draft offers
/// only these: none — to connect one, one — no choice between agents.
pub(crate) fn connected_factories(cx: &App) -> Vec<Arc<dyn AgentFactory>> {
    let Some(ready) = cx.try_global::<ReadyAgents>() else {
        return Vec::new();
    };
    crate::base::agent_registry::enabled_factories(cx)
        .into_iter()
        .filter(|factory| ready.0.contains(factory.descriptor().id.as_str()))
        .collect()
}

/// The agent of a remembered open session (`"claude"` for those saved before there were others).
pub(in crate::agents::model::store) fn open_agent<'a>(open: &'a OpenSessions, id: &str) -> &'a str {
    open.agents.get(id).map_or("claude", String::as_str)
}

/// Takes `agent_id`'s sessions out of `pending`, in their order, with the active one among them.
pub(in crate::agents::model::store) fn take_agent_sessions(
    pending: &mut OpenSessions,
    agent_id: &str,
) -> OpenSessions {
    let (taken, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut pending.sessions)
        .into_iter()
        .partition(|(id, _)| open_agent(pending, id) == agent_id);
    pending.sessions = kept;
    let active = pending
        .active
        .take_if(|active| taken.iter().any(|(id, _)| id == active));
    let agents = taken
        .iter()
        .filter_map(|(id, _)| pending.agents.remove_entry(id))
        .collect();
    OpenSessions {
        sessions: taken,
        active,
        agents,
    }
}

/// What is saved for the root: the window's open sessions, then the remembered ones whose agent
/// hasn't brought them back yet. A remembered one the window has open itself (reopened from the
/// history) is the window's from now on and leaves `pending`.
pub(in crate::agents::model::store) fn with_pending(
    mut open: OpenSessions,
    pending: &mut OpenSessions,
) -> OpenSessions {
    let in_window = |id: &String| open.sessions.iter().any(|(known, _)| known == id);
    pending.sessions.retain(|(id, _)| !in_window(id));
    pending.agents.retain(|id, _| !in_window(id));
    if pending.active.as_ref().is_some_and(in_window) {
        pending.active = None;
    }
    open.sessions.extend(pending.sessions.iter().cloned());
    open.agents.extend(
        pending
            .agents
            .iter()
            .map(|(id, agent)| (id.clone(), agent.clone())),
    );
    if open.active.is_none() {
        open.active = pending.active.clone();
    }
    open
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::history::SessionPlace;

    fn open_of(entries: &[(&str, &str)], active: Option<&str>) -> OpenSessions {
        OpenSessions {
            sessions: entries
                .iter()
                .map(|(id, _)| (id.to_string(), SessionPlace::Editor))
                .collect(),
            active: active.map(str::to_string),
            agents: entries
                .iter()
                .map(|(id, agent)| (id.to_string(), agent.to_string()))
                .collect(),
        }
    }

    #[test]
    fn tabs_of_an_agent_not_back_yet_are_kept() {
        let mut pending = open_of(
            &[("c1", "claude"), ("g1", "gemini"), ("c2", "claude")],
            Some("g1"),
        );
        // Claude is ready first: its tabs come back, Gemini's wait.
        let claude = take_agent_sessions(&mut pending, "claude");
        assert_eq!(claude, open_of(&[("c1", "claude"), ("c2", "claude")], None));
        assert_eq!(pending, open_of(&[("g1", "gemini")], Some("g1")));
        // The window saves its tabs (one closed meanwhile): Gemini's stay in what is saved.
        let saved = with_pending(open_of(&[("c2", "claude")], None), &mut pending);
        assert_eq!(
            saved,
            open_of(&[("c2", "claude"), ("g1", "gemini")], Some("g1"))
        );
        assert_eq!(pending, open_of(&[("g1", "gemini")], Some("g1")));
        // Gemini's tab reopened from the history is the window's from then on.
        let saved = with_pending(open_of(&[("g1", "gemini")], None), &mut pending);
        assert_eq!(saved, open_of(&[("g1", "gemini")], None));
        assert_eq!(pending, OpenSessions::default());
    }

    #[test]
    fn sessions_saved_before_other_agents_are_claudes() {
        let mut pending = open_of(&[("g1", "gemini")], None);
        pending
            .sessions
            .insert(0, ("old".to_string(), SessionPlace::Editor));
        assert_eq!(open_agent(&pending, "old"), "claude");
        let claude = take_agent_sessions(&mut pending, "claude");
        assert_eq!(
            claude.sessions,
            vec![("old".to_string(), SessionPlace::Editor)]
        );
        assert_eq!(pending, open_of(&[("g1", "gemini")], None));
    }
}

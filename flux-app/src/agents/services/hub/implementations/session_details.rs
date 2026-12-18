use std::path::Path;
use std::time::SystemTime;

use flux_agent::{ContextUsage, EntryKind, ModeRole, SavedSession, Session};
use flux_plugin::claude_remote::{RemoteContext, RemoteMode, RemoteSession, SessionState};
use gpui::App;

use crate::agents::services::hub::agent_display_name;

// --- Conversions ---

pub(in crate::agents::services::hub) fn no_session() -> String {
    "No such session".into()
}

pub(in crate::agents::services::hub) fn seconds(at: SystemTime) -> i64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// A path for a plugin: relative to the project when inside it.
pub(in crate::agents::services::hub) fn relative(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

pub(in crate::agents::services::hub) fn remote_mode(role: ModeRole) -> RemoteMode {
    match role {
        ModeRole::Default => RemoteMode::Ask,
        ModeRole::AcceptEdits => RemoteMode::AcceptEdits,
        ModeRole::Plan => RemoteMode::Plan,
        ModeRole::BypassPermissions => RemoteMode::Bypass,
        ModeRole::DontAsk | ModeRole::Auto | ModeRole::Custom => RemoteMode::Other,
    }
}

/// The agent mode role of a plugin's remote mode; `Other` isn't set remotely.
pub(in crate::agents::services::hub) fn mode_role(mode: RemoteMode) -> Option<ModeRole> {
    match mode {
        RemoteMode::Ask => Some(ModeRole::Default),
        RemoteMode::AcceptEdits => Some(ModeRole::AcceptEdits),
        RemoteMode::Plan => Some(ModeRole::Plan),
        RemoteMode::Bypass => Some(ModeRole::BypassPermissions),
        RemoteMode::Other => None,
    }
}

pub(in crate::agents::services::hub) fn remote_context(ctx: ContextUsage) -> RemoteContext {
    RemoteContext {
        used: ctx.used,
        max: ctx.max,
        percent: (ctx.fraction() * 100.0).round().clamp(0.0, 100.0) as u8,
    }
}

pub(in crate::agents::services::hub) fn session_model_name(model: &Session) -> Option<String> {
    let active = model.info.model.as_deref()?;
    if let Some(found) = model
        .models
        .iter()
        .find(|m| m.id == active || m.resolved.as_deref() == Some(active))
    {
        return Some(found.display_name.clone());
    }
    Some(active.to_string())
}

/// An unloaded session of a pult: what its transcript's listing knows.
pub(in crate::agents::services::hub) fn unloaded_session(
    saved: &SavedSession,
    root: Option<&Path>,
    cx: &App,
) -> RemoteSession {
    let agent = saved.agent_id.as_str().to_string();
    let agent_name = agent_display_name(&agent, cx);
    RemoteSession {
        id: saved.id.clone(),
        agent,
        agent_name,
        project: root
            .map(|root| root.to_string_lossy().into_owned())
            .unwrap_or_default(),
        title: saved.title.clone(),
        state: SessionState::Unloaded,
        activity: String::new(),
        mode: RemoteMode::Ask,
        window: None,
        updated: seconds(saved.modified),
        request: None,
        unseen: false,
        context: None,
        model: None,
    }
}

/// When the user last wrote in the session.
pub(in crate::agents::services::hub) fn last_message_at(model: &Session) -> Option<SystemTime> {
    model
        .entries
        .iter()
        .rev()
        .find_map(|entry| match &entry.kind {
            EntryKind::User(user) => user.at,
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_both_ways() {
        for mode in [
            RemoteMode::Ask,
            RemoteMode::AcceptEdits,
            RemoteMode::Plan,
            RemoteMode::Bypass,
        ] {
            assert_eq!(remote_mode(mode_role(mode).unwrap()), mode);
        }
        assert_eq!(mode_role(RemoteMode::Other), None);
        assert_eq!(remote_mode(ModeRole::DontAsk), RemoteMode::Other);
    }
}

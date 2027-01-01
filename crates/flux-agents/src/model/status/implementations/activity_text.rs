use std::time::Instant;

use flux_agent::{EntryKind, PendingKind, Session, ToolCall, ToolState};

use crate::model::cards::run_title;
use crate::model::status::{
    Glance, GlanceState, Line, Phrase, Tone, clip, compact_elapsed, glance, turn_stopped,
};
use crate::model::transcript::{config_of, first_line, run_tool, tool_display_name, tool_summary};
use flux_base::i18n::{tr, trf, trn};

/// A command's text in a phrase, at most.
const PHRASE_COMMAND_CHARS: usize = 40;

/// The phrase of a session from its model; `finished` — when it finished its work out of sight and
/// the result isn't seen yet: it reads "Done · N files". An idle session seen since has no phrase
/// (the console tells when it last worked); one that never worked reads "Ready".
#[cfg(test)]
pub fn phrase(model: &Session, finished: Option<Instant>) -> Phrase {
    phrase_for(model, "Claude", finished)
}

/// The phrase of a session from its model, naming `agent_name` in permission/plan prompts (e.g.
/// "Claude wants to run a command", "Gemini's plan is ready") and including the last turn's
/// duration when finished. `finished` is when it finished its work out of sight and the result
/// isn't seen yet.
pub fn phrase_for(model: &Session, agent_name: &str, finished: Option<Instant>) -> Phrase {
    let glance = glance(model);
    let phrase = |text: String, tone| Phrase { text, tone };
    match glance.state {
        GlanceState::Waiting => {
            let text = match model.pending.first() {
                Some(pending) => match &pending.kind {
                    PendingKind::Questions(questions) => match questions.first() {
                        Some(question) => trf("Asks: {0}", &[&question.question]),
                        None => tr("Waiting for your answer").to_string(),
                    },
                    PendingKind::Plan { .. } => trf("{0}'s plan is ready", &[&agent_name]),
                    PendingKind::Edit(_) => trf("{0} wants to edit a file", &[&agent_name]),
                    PendingKind::Tool if run_title(&pending.tool).is_some() => {
                        run_title(&pending.tool)
                            .map_or("", |(_, title)| title)
                            .to_string()
                    }
                    PendingKind::Tool => {
                        let is_cmd = pending.input.get("command").is_some()
                            || pending.tool.eq_ignore_ascii_case("bash")
                            || pending.tool.eq_ignore_ascii_case("run_command");
                        if is_cmd {
                            trf("{0} wants to run a command", &[&agent_name])
                        } else {
                            trf(
                                "{0} asks permission: {1}",
                                &[&agent_name, &pending.display_name],
                            )
                        }
                    }
                },
                None => tr("Waiting for your answer").to_string(),
            };
            phrase(text, Tone::Warning)
        }
        GlanceState::Working => {
            let text = doing(model);
            let text = match glance.since {
                Some(since) => format!("{text} · {}", compact_elapsed(since.elapsed())),
                None => text,
            };
            phrase(text, Tone::Accent)
        }
        GlanceState::Starting => phrase(tr("Starting…").to_string(), Tone::Muted),
        GlanceState::Idle => {
            if finished.is_some() {
                let files = model.changed_files.len();
                let dur = model
                    .entries
                    .iter()
                    .rev()
                    .find_map(|entry| match &entry.kind {
                        EntryKind::TurnEnd(s) if !s.duration.is_zero() => {
                            Some(compact_elapsed(s.duration))
                        }
                        _ => None,
                    });
                let (said, tone) = match turn_stopped(&model.entries) {
                    true => (tr("Stopped"), Tone::Muted),
                    false => (tr("Done"), Tone::Success),
                };
                let mut parts = vec![said.to_string()];
                if files > 0 {
                    parts.push(trn(files, "{n} file", "{n} files"));
                }
                if let Some(dur) = dur {
                    parts.push(dur);
                }
                return phrase(parts.join(" · "), tone);
            }
            let worked = model
                .entries
                .iter()
                .any(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)));
            if worked {
                // Seen: nothing to tell but when it last worked — the console's to say.
                phrase(String::new(), Tone::Muted)
            } else {
                phrase(tr("Ready").to_string(), Tone::Muted)
            }
        }
        GlanceState::Failed => phrase(tr("Stopped with an error").to_string(), Tone::Error),
        GlanceState::Stopped => phrase(tr("Stopped").to_string(), Tone::Muted),
    }
}

/// What a session does now in one line, as the console's row says it but without its clock (the
/// hub of remote work, API 0.6: the line changes only when the work does), naming the session's
/// own agent ("Gemini wants to run a command"); empty when nothing runs.
pub(crate) fn activity(model: &Session, agent_name: &str) -> String {
    match glance(model).state {
        GlanceState::Working => doing(model),
        GlanceState::Waiting | GlanceState::Starting => phrase_for(model, agent_name, None).text,
        GlanceState::Idle | GlanceState::Failed | GlanceState::Stopped => String::new(),
    }
}

/// What a working session does: its newest running call, else what it streams.
fn doing(model: &Session) -> String {
    let running = model
        .entries
        .iter()
        .rev()
        .find_map(|entry| match &entry.kind {
            EntryKind::Tool(tool) if tool.state == ToolState::Running => Some(tool),
            _ => None,
        });
    if let Some(tool) = running {
        let file = |path: &std::path::Path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string_lossy().into_owned())
        };
        return match &tool.call {
            ToolCall::Command {
                description: Some(description),
                ..
            } if !description.trim().is_empty() => description.trim().to_string(),
            ToolCall::Command { command, .. } => trf(
                "Running {0}",
                &[&clip(&first_line(command), PHRASE_COMMAND_CHARS)],
            ),
            ToolCall::Read { path, .. } => trf("Reading {0}", &[&file(path)]),
            ToolCall::Edit { path, .. }
            | ToolCall::Write { path, .. }
            | ToolCall::NotebookEdit { path } => trf("Editing {0}", &[&file(path)]),
            ToolCall::Search { .. } | ToolCall::Glob { .. } => tr("Searching").to_string(),
            ToolCall::WebSearch { .. } => tr("Searching the web").to_string(),
            ToolCall::WebFetch { url } => trf("Reading {0}", &[&host(url)]),
            ToolCall::Subagent { description, .. } => trf("Agent: {0}", &[description]),
            _ if run_tool(tool).is_some() => {
                let said = tool_summary(tool, &model.info.cwd, &model.tasks);
                let about = config_of(model, tool).map_or(said.detail, |(name, _)| name);
                match about.is_empty() {
                    true => said.title.to_string(),
                    false => format!("{} · {}", said.title, clip(&about, PHRASE_COMMAND_CHARS)),
                }
            }
            _ => trf("Running {0}", &[&tool_display_name(&tool.name)]),
        };
    }
    match model.entries.last().map(|entry| &entry.kind) {
        Some(EntryKind::Thinking { .. }) => tr("Thinking").to_string(),
        Some(EntryKind::Text {
            streaming: true, ..
        }) => tr("Writing").to_string(),
        _ => tr("Working…").to_string(),
    }
}

/// `"docs.rs"` of `<https://docs.rs/gpui/latest>`.
pub(in crate::model::status) fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .to_string()
}

pub(crate) fn lines(glance: &Glance, finished: Option<Instant>) -> Vec<Line> {
    let time = glance.since.map(|since| compact_elapsed(since.elapsed()));
    let mut lines = Vec::new();
    match glance.state {
        GlanceState::Waiting => lines.push(Line::Waiting(match &glance.waiting {
            Some(what) => trf("Waiting for your answer: {0}", &[what]),
            None => tr("Waiting for your answer").to_string(),
        })),
        GlanceState::Working => {
            if let Some(command) = &glance.command {
                lines.push(Line::Command {
                    label: command.label.clone(),
                    time: time.clone(),
                });
            }
        }
        _ => {}
    }
    if !glance.agents.is_empty() {
        let tools: Vec<&str> = glance
            .agents
            .iter()
            .filter_map(|agent| agent.detail.as_deref())
            .collect();
        let mut text = trn(
            glance.agents.len(),
            "{n} subagent works",
            "{n} subagents work",
        );
        if !tools.is_empty() {
            text = format!("{text}: {}", tools.join(", "));
        }
        lines.push(Line::Agents {
            text,
            time: time.clone().filter(|_| glance.command.is_none()),
        });
    }
    if glance.background > 0 {
        lines.push(Line::Background(trn(
            glance.background,
            "{n} background task",
            "{n} background tasks",
        )));
    }
    if glance.state == GlanceState::Working && lines.is_empty() {
        lines.push(Line::Working { time });
    }
    match glance.state {
        GlanceState::Idle => lines.push(Line::State(match finished {
            Some(at) => format!(
                "{} · {}",
                tr("Done"),
                trf("{0} ago", &[&compact_elapsed(at.elapsed())])
            ),
            None => tr("Ready").to_string(),
        })),
        GlanceState::Starting => lines.push(Line::State(tr("Starting…").to_string())),
        GlanceState::Stopped => lines.push(Line::State(tr("Stopped").to_string())),
        GlanceState::Failed => lines.push(Line::State(tr("Stopped with an error").to_string())),
        _ => {}
    }
    lines
}

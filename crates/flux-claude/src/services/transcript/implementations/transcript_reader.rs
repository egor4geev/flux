use std::time::{Duration, SystemTime};

use flux_agent::session::{Change, EntryKind, Notice, Session, TurnSummary};
use flux_agent::types::parse_time;
use serde_json::{Value, json};

use crate::protocol;
use crate::services::transcript::{Reader, Turn, UserLine, strip_ansi, tag, user_line};
use crate::translate::ClaudeTranslator;

impl Reader {
    pub(in crate::services::transcript) fn new(session: Session) -> Self {
        Reader {
            session,
            translator: ClaudeTranslator::new(),
            model: None,
            first_prompt: None,
            turn: None,
            agents: Vec::new(),
        }
    }

    /// One line of the conversation; `parent` — the Agent call whose subagent wrote it.
    pub(in crate::services::transcript) fn line(&mut self, line: &Value, parent: Option<&str>) {
        let at = line["timestamp"].as_str().and_then(parse_time);
        self.read(line, parent, at);
        // The turn lasts until its last message (a compaction later doesn't lengthen it; a new
        // prompt has started a turn of its own by now).
        if parent.is_none()
            && matches!(
                line["type"].as_str(),
                Some("user" | "assistant" | "attachment")
            )
            && let Some(turn) = &mut self.turn
        {
            turn.last = at.or(turn.last);
        }
    }

    fn read(&mut self, line: &Value, parent: Option<&str>, at: Option<SystemTime>) {
        match line["type"].as_str() {
            Some("user") if parent.is_some() => self.frame(line, parent, at),
            Some("user") => match user_line(line) {
                Some(UserLine::Prompt { text, images }) => {
                    if text.is_empty() && images.is_empty() {
                        return;
                    }
                    self.start_turn(at);
                    if self.first_prompt.is_none() && !text.is_empty() {
                        self.first_prompt = Some(text.clone());
                    }
                    let uuid = line["uuid"].as_str().map(str::to_string);
                    self.session.restore_user(uuid, text, images, at);
                }
                Some(UserLine::Command(command)) => {
                    self.start_turn(at);
                    let uuid = line["uuid"].as_str().map(str::to_string);
                    self.session.restore_user(uuid, command, Vec::new(), at);
                }
                Some(UserLine::Output(text)) => {
                    if !text.trim().is_empty() {
                        self.session
                            .restore_entry(EntryKind::Notice(Notice::LocalCommand {
                                text,
                                raw: Value::Null,
                            }));
                    }
                }
                // A `!` command isn't a turn of Claude: its records go into the conversation as
                // they are (the next prompt starts the turn).
                Some(UserLine::Shell(command)) => self.session.restore_shell(command),
                Some(UserLine::ShellOutput(output, code)) => {
                    if !self.session.restore_shell_output(output.clone(), code)
                        && !output.trim().is_empty()
                    {
                        self.session
                            .restore_entry(EntryKind::Notice(Notice::LocalCommand {
                                text: output,
                                raw: Value::Null,
                            }));
                    }
                }
                Some(UserLine::Frame) => {
                    self.frame(line, None, at);
                    if self.session.last_entry() == Some(&EntryKind::Notice(Notice::Interrupted))
                        && let Some(turn) = &mut self.turn
                    {
                        turn.interrupted = true;
                    }
                }
                None => {}
            },
            Some("assistant") => {
                if line["isApiErrorMessage"] == true {
                    let text = line["message"]["content"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find_map(|block| block["text"].as_str())
                        .unwrap_or_default()
                        .to_string();
                    self.session.restore_entry(EntryKind::Notice(Notice::Error {
                        kind: line["error"].as_str().unwrap_or("api_error").to_string(),
                        text,
                    }));
                    return;
                }
                if parent.is_none() {
                    if let Some(model) = line["message"]["model"]
                        .as_str()
                        .filter(|model| !model.is_empty() && !model.starts_with('<'))
                    {
                        self.model = Some(model.to_string());
                    }
                    if let Some(turn) = &mut self.turn {
                        turn.answered = true;
                    }
                }
                self.frame(line, parent, at);
            }
            Some("system") if parent.is_none() => self.system(line),
            Some("attachment") if parent.is_none() => {
                // A message the user wrote while Claude worked reached it in the middle of the
                // turn.
                let attachment = &line["attachment"];
                if attachment["type"] == "queued_command"
                    && attachment["commandMode"] == "prompt"
                    && attachment["isMeta"] != true
                    && let Some(text) = attachment["prompt"]
                        .as_str()
                        .map(str::trim)
                        .filter(|text| !text.is_empty())
                {
                    let uuid = line["uuid"].as_str().map(str::to_string);
                    self.session
                        .restore_user(uuid, text.to_string(), Vec::new(), at);
                }
            }
            _ => {}
        }
    }

    /// A message the live session would get as a frame: Claude's blocks, tool results.
    fn frame(&mut self, line: &Value, parent: Option<&str>, at: Option<SystemTime>) {
        let mut frame = json!({
            "type": line["type"],
            "message": line["message"],
            "uuid": line["uuid"],
            "parent_tool_use_id": parent,
        });
        if let Some(result) = line.get("toolUseResult").filter(|result| !result.is_null()) {
            frame["tool_use_result"] = result.clone();
        }
        let events = self.translator.translate_frame(&protocol::parse(frame));
        for event in events {
            let changes = self.session.apply_event(event);
            for change in changes {
                if let Change::FilesChanged(paths) = change
                    && let Some(at) = at
                {
                    for path in paths {
                        self.session.restore_changed_at(&path, at);
                    }
                }
            }
        }
        // An Agent call of the main conversation: its subagent's transcript comes later.
        if parent.is_none()
            && let Some(result) = line.get("toolUseResult")
            && let Some(agent) = result["agentId"].as_str()
            && let Some(id) = line["message"]["content"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|block| block["type"] == "tool_result")
                .and_then(|block| block["tool_use_id"].as_str())
        {
            self.agents.push((id.to_string(), agent.to_string()));
        }
    }

    fn system(&mut self, line: &Value) {
        let content = || {
            line["content"]
                .as_str()
                .unwrap_or_default()
                .trim()
                .to_string()
        };
        match line["subtype"].as_str() {
            Some("turn_duration") => {
                let duration = line["durationMs"].as_u64().map(Duration::from_millis);
                self.finish_turn(duration);
            }
            Some("compact_boundary") => {
                // The turn before the compaction ends above its notice.
                self.finish_turn(None);
                let metadata = &line["compactMetadata"];
                self.session
                    .restore_entry(EntryKind::Notice(Notice::Compacted {
                        trigger: metadata["trigger"].as_str().unwrap_or("manual").to_string(),
                        pre_tokens: metadata["preTokens"].as_u64(),
                        post_tokens: metadata["postTokens"].as_u64(),
                    }));
            }
            Some("local_command") => {
                let text = content();
                if let Some(name) = tag(&text, "command-name") {
                    let args = tag(&text, "command-args").unwrap_or_default();
                    let command = format!("{name} {args}").trim_end().to_string();
                    let at = line["timestamp"].as_str().and_then(parse_time);
                    self.start_turn(at);
                    self.session.restore_user(None, command, Vec::new(), at);
                } else if let Some(output) = tag(&text, "local-command-stdout") {
                    let output = strip_ansi(&output);
                    if !output.trim().is_empty() {
                        self.session
                            .restore_entry(EntryKind::Notice(Notice::LocalCommand {
                                text: output,
                                raw: Value::Null,
                            }));
                    }
                }
            }
            Some("informational" | "model_refusal_fallback" | "model_refusal_no_fallback") => {
                let text = content();
                if !text.is_empty() {
                    let level = line["level"].as_str().unwrap_or("info").to_string();
                    self.session
                        .restore_entry(EntryKind::Notice(Notice::Info { level, text }));
                }
            }
            _ => {}
        }
    }

    /// A new prompt: the turn before it ends, if it hasn't yet.
    fn start_turn(&mut self, at: Option<SystemTime>) {
        self.finish_turn(None);
        self.turn = Some(Turn {
            started: at,
            last: at,
            answered: false,
            interrupted: false,
        });
    }

    /// The turn's end line: the CLI's own duration (`turn_duration`), else the time between the
    /// prompt and the turn's last line. A turn without Claude's answer (a local command) has none.
    pub(in crate::services::transcript) fn finish_turn(&mut self, duration: Option<Duration>) {
        let Some(turn) = self.turn.take() else {
            return;
        };
        if !turn.answered && !turn.interrupted {
            return;
        }
        let duration = duration
            .or_else(|| turn.last?.duration_since(turn.started?).ok())
            .unwrap_or_default();
        self.session.restore_entry(EntryKind::TurnEnd(TurnSummary {
            duration,
            cost_usd: 0.,
            is_error: turn.interrupted,
            reason: turn.interrupted.then(|| "aborted_streaming".to_string()),
            errors: Vec::new(),
            new_lsp_errors: None,
        }));
    }
}

//! A saved session read into the session model: the active branch of the conversation and
//! the subagents' transcripts.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::{fs, io};

use flux_agent::session::Session;
use flux_agent::types::AgentId;
use serde_json::Value;

use crate::factory::AGENT_ID;
use crate::services::transcript::{Reader, Titles, shorten};

/// A subagent's transcript larger than this isn't read into the conversation (its call still
/// shows its result).
const SUBAGENT_LIMIT: u64 = 8 * 1024 * 1024;

/// A saved session as the chat shows it: the conversation (the user's messages, Claude's text and
/// thinking, tool calls with their results, subagents inside their calls), the title, the files
/// Claude changed with their text before the first change. No process runs: the status is
/// [`crate::Status::Idle`] and the next message resumes the session (`--resume`).
pub fn load(path: &Path, cwd: PathBuf) -> io::Result<Session> {
    let bytes = fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<Value> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let mut titles = Titles::default();
    for line in &lines {
        titles.read(line);
    }
    let mut reader = Reader::new(Session::new(AgentId::from(AGENT_ID), cwd));
    // The file's name is the id `--resume` takes (a forked session's lines may carry the id of
    // the one it came from).
    reader.session.info.session_id = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::to_string)
        .or_else(|| {
            lines
                .iter()
                .find_map(|line| line["sessionId"].as_str().map(str::to_string))
        });
    for index in active_chain(&lines) {
        reader.line(&lines[index], None);
    }
    reader.finish_turn(None);
    // Subagents: each one's conversation goes into its call.
    let agents = reader.agents.clone();
    if let Some(dir) = path
        .file_stem()
        .map(|stem| path.with_file_name(stem).join("subagents"))
    {
        for (tool_use_id, agent_id) in agents {
            let file = dir.join(format!("agent-{agent_id}.jsonl"));
            if fs::metadata(&file).is_ok_and(|meta| meta.len() <= SUBAGENT_LIMIT)
                && let Ok(text) = fs::read_to_string(&file)
            {
                for line in text
                    .lines()
                    .filter_map(|line| serde_json::from_str(line).ok())
                {
                    reader.line(&line, Some(&tool_use_id));
                }
            }
        }
    }
    let mut session = reader.session;
    session.finish_restore();
    session.info.title = titles
        .best()
        .or_else(|| reader.first_prompt.as_deref().map(shorten));
    session.info.model = reader.model;
    Ok(session)
}

/// The lines of the active branch of the conversation, oldest first: from the last message back
/// through `parentUuid` (past a compaction — through `logicalParentUuid`). Lines of subagents and
/// of abandoned branches (a rewind) are left out.
fn active_chain(lines: &[Value]) -> Vec<usize> {
    let mut by_uuid: HashMap<&str, usize> = HashMap::new();
    let mut leaf = None;
    for (index, line) in lines.iter().enumerate() {
        let Some(uuid) = line["uuid"].as_str() else {
            continue;
        };
        if !matches!(
            line["type"].as_str(),
            Some("user" | "assistant" | "system" | "attachment")
        ) || line["isSidechain"] == true
        {
            continue;
        }
        by_uuid.insert(uuid, index);
        leaf = Some(index);
    }
    let mut chain = Vec::new();
    let mut seen = HashSet::new();
    let mut next = leaf;
    while let Some(index) = next {
        if !seen.insert(index) {
            break;
        }
        chain.push(index);
        let line = &lines[index];
        next = line["parentUuid"]
            .as_str()
            .or_else(|| line["logicalParentUuid"].as_str())
            .and_then(|uuid| by_uuid.get(uuid).copied());
    }
    chain.reverse();
    chain
}

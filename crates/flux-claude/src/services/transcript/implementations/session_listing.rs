//! The history: the project's saved sessions from the beginning and the end of each
//! transcript, kept while a transcript is as it was.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use flux_agent::session::SavedSession;
use flux_agent::types::AgentId;
use serde_json::Value;

use crate::factory::AGENT_ID;
use crate::services::transcript::{Titles, first_prompt, project_dir, shorten};

/// How much of a transcript's beginning and end the history reads: a long one is tens of
/// megabytes, while the first prompt is near the start and the title is written after every turn.
const HEAD_BYTES: u64 = 64 * 1024;

const TAIL_BYTES: u64 = 128 * 1024;

/// The project's saved sessions, the most recent first. Reads only the beginning and the end of
/// each transcript: a long one is tens of megabytes. A transcript without a prompt of the user (a
/// session that never got one) isn't listed.
pub fn list(projects: &Path, root: &Path) -> Vec<SavedSession> {
    let Ok(entries) = fs::read_dir(project_dir(projects, root)) else {
        return Vec::new();
    };
    let mut sessions: Vec<SavedSession> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl") && path.is_file())
        .filter_map(|path| summary(&path))
        .collect();
    sessions.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.id.cmp(&b.id)));
    sessions
}

/// [`summarize`], unless the transcript is as it was: the summaries made, by path, are kept with
/// their size and time. The history is listed again on every status change of a session
/// (2026-10-16: 28 transcripts of 1.4 GB — ~5 MB of JSON parsed each time, on every tool call).
fn summary(path: &Path) -> Option<SavedSession> {
    static SUMMARIES: OnceLock<Mutex<HashMap<PathBuf, SavedSession>>> = OnceLock::new();
    let summaries = SUMMARIES.get_or_init(Default::default);
    let metadata = fs::metadata(path).ok()?;
    let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    if let Ok(summaries) = summaries.lock()
        && let Some(saved) = summaries.get(path)
        && saved.size == Some(metadata.len())
        && saved.modified == modified
    {
        return Some(saved.clone());
    }
    let saved = summarize(path)?;
    if let Ok(mut summaries) = summaries.lock() {
        summaries.insert(path.to_path_buf(), saved.clone());
    }
    Some(saved)
}

/// What the history shows of one transcript.
fn summarize(path: &Path) -> Option<SavedSession> {
    let id = path.file_stem()?.to_str()?.to_string();
    let metadata = fs::metadata(path).ok()?;
    let size = metadata.len();
    let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    let mut file = File::open(path).ok()?;
    let head = read_lines(&mut file, 0, HEAD_BYTES.min(size), size);
    let tail = if size > HEAD_BYTES {
        let start = size.saturating_sub(TAIL_BYTES).max(HEAD_BYTES);
        read_lines(&mut file, start, size - start, size)
    } else {
        Vec::new()
    };

    let mut prompt = None;
    let mut branch = None;
    let mut titles = Titles::default();
    let mut last_prompt = None;
    for line in head.iter().chain(&tail) {
        titles.read(line);
        if line["type"] == "last-prompt"
            && let Some(text) = line["lastPrompt"].as_str().filter(|text| !text.is_empty())
        {
            last_prompt = Some(text.to_string());
        }
    }
    for line in &head {
        if branch.is_none() {
            branch = line["gitBranch"]
                .as_str()
                .filter(|branch| !branch.is_empty())
                .map(str::to_string);
        }
        if prompt.is_none() {
            prompt = first_prompt(line);
        }
    }
    // The first prompt didn't fit in the head (a long paste, a picture): the last one stands in.
    let prompt = prompt.or(last_prompt);
    let title = titles.best().or_else(|| prompt.as_deref().map(shorten))?;
    Some(SavedSession {
        agent_id: AgentId::from(AGENT_ID),
        id,
        title,
        prompt,
        branch,
        modified,
        size: Some(size),
        path: Some(path.to_path_buf()),
    })
}

/// The whole lines of `length` bytes of the file from `start`: a line cut at either end is left
/// out (unless it is the file's own start or end).
fn read_lines(file: &mut File, start: u64, length: u64, size: u64) -> Vec<Value> {
    let mut bytes = Vec::with_capacity(length as usize);
    if file.seek(SeekFrom::Start(start)).is_err()
        || file.take(length).read_to_end(&mut bytes).is_err()
    {
        return Vec::new();
    }
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    if start + length < size {
        let end = text.rfind('\n').map_or(0, |end| end + 1);
        text.truncate(end);
    }
    let text = if start > 0 {
        text.find('\n').map_or("", |at| &text[at + 1..])
    } else {
        &text[..]
    };
    text.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use flux_agent::{Entry, EntryKind, Notice, ToolCall, ToolEntry};

use crate::agents::ui::transcript::{Item, TranscriptState, hash_entry};

/// A step that folds into a group: thinking, and the tools that only look around (read, search,
/// fetch) or keep notes (tasks), the skills and other tools' calls.
pub(crate) fn is_minor(kind: &EntryKind) -> bool {
    match kind {
        EntryKind::Thinking { .. } => true,
        EntryKind::Tool(tool) if matches!(tool.call, ToolCall::Command { .. }) => {
            matches!(&tool.call, ToolCall::Command { command, background: false, .. }
                if is_inspection_command(command))
                && tool
                    .result
                    .as_ref()
                    .is_none_or(|result| result.diffs.is_empty())
        }
        EntryKind::Tool(tool) => matches!(
            tool.call,
            ToolCall::Read { .. }
                | ToolCall::Search { .. }
                | ToolCall::Glob { .. }
                | ToolCall::WebFetch { .. }
                | ToolCall::WebSearch { .. }
                | ToolCall::TaskCreate { .. }
                | ToolCall::TaskUpdate { .. }
                | ToolCall::TodoWrite { .. }
                | ToolCall::Skill { .. }
                | ToolCall::Mcp { .. }
                | ToolCall::EnterPlanMode
                | ToolCall::Other { .. }
        ),
        _ => false,
    }
}

/// A small set of commands used to inspect a project. Shell scripts and commands with options
/// that can write files or launch other programs keep their own cards.
fn is_inspection_command(command: &str) -> bool {
    if command.contains(['\n', '\r', ';', '|', '&', '<', '>', '$', '`']) {
        return false;
    }
    let Some(argv) = shlex::split(command) else {
        return false;
    };
    let Some((program, args)) = argv.split_first() else {
        return false;
    };
    let has_option = |name: &str| {
        args.iter().any(|arg| {
            arg == name
                || arg
                    .strip_prefix(name)
                    .is_some_and(|rest| rest.starts_with('='))
        })
    };
    match program.as_str() {
        "cat" | "ls" | "pwd" => true,
        "rg" => !has_option("--pre"),
        "sed" => {
            matches!(args, [flag, script, ..] if flag == "-n" && script.strip_suffix('p')
            .is_some_and(|address| address.bytes().all(|byte| byte.is_ascii_digit() || byte == b',')))
                && args[2..]
                    .iter()
                    .all(|arg| !arg.starts_with('-') || arg == "--")
        }
        "git" => {
            let args = if args.first().is_some_and(|arg| arg == "--no-pager") {
                &args[1..]
            } else {
                args
            };
            matches!(
                args.first().map(String::as_str),
                Some("status" | "log" | "diff")
            ) && !has_option("--output")
                && !has_option("--ext-diff")
        }
        _ => false,
    }
}

/// Top-level statements in a shell call, in source order. Quoted separators, pipelines and
/// compound statements stay intact. Keep conditional operators with the statement they follow.
pub(in crate::agents::ui::transcript) fn shell_command_chain(command: &str) -> Option<Vec<&str>> {
    if !command.contains(['\n', ';', '&', '|']) {
        return None;
    }
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(command, None)?;
    let root = tree.root_node();
    if root.has_error() {
        return None;
    }

    let mut pending = vec![root];
    let mut starts = Vec::new();
    while let Some(node) = pending.pop() {
        match node.kind() {
            "program" | "list" => {
                pending.extend(
                    (0..node.named_child_count())
                        .rev()
                        .filter_map(|index| node.named_child(index as u32)),
                );
            }
            "comment" => {}
            _ => starts.push(node.start_byte()),
        }
    }
    if starts.len() < 2 {
        return None;
    }
    starts[0] = 0;
    starts.push(command.len());
    Some(
        starts
            .windows(2)
            .map(|range| command[range[0]..range[1]].trim())
            .collect(),
    )
}

pub(in crate::agents::ui::transcript) fn command_output(tool: &ToolEntry) -> (&str, &str, bool) {
    let Some(result) = &tool.result else {
        return ("", "", false);
    };
    let structured = result.structured.as_ref();
    let stdout = structured
        .and_then(|result| result["stdout"].as_str())
        .unwrap_or(&result.text);
    let stderr = structured
        .and_then(|result| result["stderr"].as_str())
        .unwrap_or("");
    let interrupted = structured
        .and_then(|result| result["interrupted"].as_bool())
        .unwrap_or(false);
    (stdout, stderr, interrupted)
}

/// The user's side of the conversation: their messages and `!` commands.
fn is_user_side(kind: &EntryKind) -> bool {
    matches!(kind, EntryKind::User(_) | EntryKind::Shell(_))
}

/// The item starts a turn of Claude's — after the user's message, a turn's end or a compaction —
/// and gets the avatar. The end of a turn and a separator never carry it.
pub(in crate::agents::ui::transcript) fn leads_turn(
    entries: &[Entry],
    items: &[Item],
    index: usize,
) -> bool {
    let carries = match items[index].kind(entries) {
        None => true,
        Some(kind) => !is_user_side(kind) && !is_turn_break(kind),
    };
    carries
        && match index.checked_sub(1) {
            None => true,
            Some(previous) => items[previous]
                .kind(entries)
                .is_some_and(|kind| is_user_side(kind) || is_turn_break(kind)),
        }
}

/// The end of a turn, or a line across the conversation (a compaction).
fn is_turn_break(kind: &EntryKind) -> bool {
    matches!(
        kind,
        EntryKind::TurnEnd(_) | EntryKind::Notice(Notice::Compacted { .. })
    )
}

/// The space above an item: wide between the user's messages and Claude's turns, tight within a
/// turn.
pub(in crate::agents::ui::transcript) fn top_gap(
    entries: &[Entry],
    items: &[Item],
    index: usize,
) -> f32 {
    let Some(previous) = index.checked_sub(1).map(|previous| items[previous]) else {
        return 14.;
    };
    let user = |item: Item| item.kind(entries).is_some_and(is_user_side);
    let current = items[index];
    match (user(previous), user(current)) {
        (false, true) => 20.,
        (true, true) => 10.,
        (true, false) => 12.,
        (false, false) if previous.kind(entries).is_some_and(is_turn_break) => 18.,
        (false, false) => 8.,
    }
}

/// What an item looks like, cheaply: when it changes, the list measures the item again.
pub(in crate::agents::ui::transcript) fn item_fingerprint(
    entries: &[Entry],
    items: &[Item],
    index: usize,
    working: bool,
    state: &TranscriptState,
) -> u64 {
    let mut hasher = DefaultHasher::new();
    leads_turn(entries, items, index).hash(&mut hasher);
    top_gap(entries, items, index).to_bits().hash(&mut hasher);
    if let Some(search) = &state.search {
        (&search.needle, search.current).hash(&mut hasher);
    }
    match items[index] {
        Item::Entry(entry) => hash_entry(&entries[entry], state, &mut hasher),
        Item::Group { start, end } => {
            7u8.hash(&mut hasher);
            (working && index + 1 == items.len()).hash(&mut hasher);
            state.opened.get(&entries[start].id).hash(&mut hasher);
            for entry in &entries[start..end] {
                hash_entry(entry, state, &mut hasher);
            }
        }
    }
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_project_inspection_without_folding_shell_edits() {
        for command in [
            "ls -la",
            "rg --files",
            "cat 'two words'",
            "sed -n '1,30p' a.rs",
            "git --no-pager diff",
        ] {
            assert!(is_inspection_command(command), "{command}");
        }
        for command in [
            "ls > files.txt",
            "cat a.txt; touch b.txt",
            "rg --pre=script text",
            "sed -ni '1,30p' a.rs",
            "git diff --output=changes.txt",
            "git commit",
        ] {
            assert!(!is_inspection_command(command), "{command}");
        }
    }

    #[test]
    fn shell_call_chains_keep_source_order_and_shell_operators() {
        assert_eq!(
            shell_command_chain("\nls\ncat counter.txt\ngit status --short\n"),
            Some(vec!["ls", "cat counter.txt", "git status --short"])
        );
        assert_eq!(
            shell_command_chain("ls && cat 'notes; old.txt' || pwd; git status --short"),
            Some(vec![
                "ls &&",
                "cat 'notes; old.txt' ||",
                "pwd;",
                "git status --short"
            ])
        );
        assert_eq!(
            shell_command_chain("if test -f x; then cat x; fi\nls | head"),
            Some(vec!["if test -f x; then cat x; fi", "ls | head"])
        );
        assert_eq!(shell_command_chain("cat 'one; two'"), None);
        assert_eq!(shell_command_chain("ls | head"), None);
        assert_eq!(shell_command_chain("ls && '"), None);
    }
}

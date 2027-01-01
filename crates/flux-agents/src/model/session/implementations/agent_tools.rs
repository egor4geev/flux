//! The tools the agents have of their own, by the names the chat's steps have them. What an
//! automation may use and what brings nobody else's text into a chat are asked of the same lists.

/// Only read or look for files.
const READERS: &[&str] = &[
    "Read",
    "Glob",
    "Grep",
    "LS",
    "View",
    "read_file",
    "list_dir",
    "find_by_name",
    "grep_search",
];

/// Write files.
const WRITERS: &[&str] = &[
    "Edit",
    "Write",
    "MultiEdit",
    "NotebookEdit",
    "write_file",
    "edit_file",
    "replace_file_content",
    "multi_replace_file_content",
];

const SHELLS: &[&str] = &[
    "Bash",
    "bash",
    "Shell",
    "shell",
    "run_shell_command",
    "execute_command",
];

const WEB: &[&str] = &[
    "WebFetch",
    "WebSearch",
    "search_web",
    "read_url_content",
    "fetch_url",
];

/// The rest of Claude's. `ReadMcpResourceTool`, `ListMcpResourcesTool`, `McpTaskCheck` and the
/// `Artifact…` ones are left out on purpose: what they bring somebody else has written.
const CLAUDE: &[&str] = &[
    "NotebookRead",
    "LSP",
    "ToolSearch",
    "Agent",
    "Task",
    "TaskOutput",
    "TaskStop",
    "TaskGet",
    "TaskList",
    "TaskCreate",
    "TaskUpdate",
    "TodoWrite",
    "BashOutput",
    "KillShell",
    "KillBash",
    "PowerShell",
    "Monitor",
    "Skill",
    "SlashCommand",
    "SendMessage",
    "ListAgents",
    "CronCreate",
    "CronDelete",
    "CronList",
    "ScheduleWakeup",
    "PushNotification",
    "EnterPlanMode",
    "ExitPlanMode",
    "EnterWorktree",
    "ExitWorktree",
    "ReportFindings",
    "StructuredOutput",
    "AskUserQuestion",
];

/// The rest of ChatGPT's, as Flux names them; those of its own agents begin with `collab_`.
const CHATGPT: &[&str] = &["Subagent", "image_generation"];

/// The rest of Gemini's; the last five are the kinds of its steps, for one without a name.
/// `view_content_chunk`, `read_resource`, `list_resources` and the browser's are left out on purpose,
/// and so is `invoke_subagent`: Gemini doesn't tell what its subagent reads.
const GEMINI: &[&str] = &[
    "view_file",
    "view_file_outline",
    "view_code_item",
    "codebase_search",
    "glob",
    "ripgrep",
    "run_command",
    "command_status",
    "send_command_input",
    "read_terminal",
    "write_to_file",
    "generate_image",
    "update_steps",
    "ask_question",
    "task_boundary",
    "notify_user",
    "read",
    "edit",
    "execute",
    "search",
    "think",
];

pub(in crate::model::session) fn is_web_tool(name: &str) -> bool {
    WEB.contains(&name)
}

pub(super) fn is_pure_read_builtin_tool(name: &str) -> bool {
    READERS.contains(&name)
}

pub(super) fn is_file_write_builtin_tool(name: &str) -> bool {
    WRITERS.contains(&name)
}

pub(super) fn is_worktree_file_builtin_tool(name: &str) -> bool {
    READERS.contains(&name) || WRITERS.contains(&name) || name == "NotebookRead"
}

pub(super) fn is_shell_builtin_tool(name: &str) -> bool {
    SHELLS.contains(&name)
}

/// An agent's own tool that shows it only the project, its own work or the user's words. A name
/// nobody has heard of isn't one.
pub(super) fn shows_own_text(name: &str) -> bool {
    [READERS, WRITERS, SHELLS, CLAUDE, CHATGPT, GEMINI]
        .iter()
        .any(|names| names.contains(&name))
        || name.starts_with("collab_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_in_one_list() {
        let lists = [READERS, WRITERS, SHELLS, WEB, CLAUDE, CHATGPT, GEMINI];
        let mut all = lists.concat();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }

    #[test]
    fn what_shows_somebody_elses_text_is_not_an_agents_own() {
        for name in [
            "ReadMcpResourceTool",
            "ListMcpResourcesTool",
            "McpTaskCheck",
            "Artifact",
            "view_content_chunk",
            "read_resource",
            "list_resources",
            "browser_subagent",
            "invoke_subagent",
            "define_subagent",
            "other",
            "tool",
            "",
            "WebFetch",
            "read_url_content",
        ] {
            assert!(!shows_own_text(name), "{name}");
        }
    }
}

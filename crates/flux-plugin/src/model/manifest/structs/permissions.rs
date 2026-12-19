use crate::api::ProjectAccess;
use crate::model::manifest::FolderPermission;

/// What a plugin may do beyond its own folder and the API's notifications, questions and windows.
/// The install question lists them; the sandbox and the API enforce them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Permissions {
    /// The project's files through the file system, and what the API tells about them: the
    /// search, Git, the problems, the answers to proposals.
    pub project: ProjectAccess,
    /// The hosts the plugin may send requests to, lowercase: "api.example.com", "*.example.com"
    /// (the domain and its subdomains), "localhost" (with 127.0.0.1 and ::1), "*" (any).
    pub network: Vec<String>,
    /// A server of its own on 127.0.0.1.
    pub server: bool,
    /// The programs the plugin may run, by name ("git"), or "*" — any.
    pub processes: Vec<String>,
    /// Terminal tabs the plugin may open and type into.
    pub terminal: bool,
    /// Folders outside the project, open to the plugin through the file system.
    pub folders: Vec<FolderPermission>,
    /// Claude Code sessions the plugin opens with its own context and requests (API 0.3): they
    /// run with the rights the user gave Claude Code.
    pub claude: bool,
    /// Every Claude session of Flux, for remote work (API 0.6, `claude-remote`): the plugin reads
    /// them, writes to them, answers Claude's questions and permissions, rolls turns back. The
    /// install question warns about it.
    pub claude_remote: bool,
    /// The user's tasks other plugins give Flux (API 0.6, `tasks`): `tasks.find`.
    pub tasks: bool,
    /// Remote inspection and control of Flux automations (API 0.8, `automations`): list/toggle
    /// flows, kill switch, resolve approvals, process/dismiss digest.
    pub automations: bool,
}

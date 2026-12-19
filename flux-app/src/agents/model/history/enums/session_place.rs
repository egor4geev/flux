// --- The open sessions of a project, between launches ---

/// Where a session's chat was: an editor tab — the only place since the console took the Claude
/// window's (part «Пульт Claude»); a pill of that window (`"panel"`) comes back as a tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPlace {
    Editor,
}

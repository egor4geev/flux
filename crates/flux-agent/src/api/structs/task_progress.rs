#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TaskProgress {
    pub description: Option<String>,
    pub last_tool: Option<String>,
    pub tokens: Option<u64>,
    pub tool_uses: Option<u64>,
    pub status: Option<String>,
    pub summary: Option<String>,
    pub background: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolState {
    Streaming,
    Waiting,
    Running,
    Done,
    Failed,
    Denied,
    Interrupted,
}

/// Live activity summary shown inside an Agent node on the canvas.
#[derive(Debug, Clone)]
pub(crate) struct ActiveNodeActivity {
    pub agent_id: String,
    pub session_id: Option<String>,
    pub label: String,
    pub working: bool,
}

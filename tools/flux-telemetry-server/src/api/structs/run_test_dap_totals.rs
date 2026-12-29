#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RunTestDapTotals {
    pub run_launch_human: u64,
    pub run_launch_agent: u64,
    pub test_run_human: u64,
    pub test_run_agent: u64,
    pub test_send_to_agent: u64,
    pub debug_launch_human: u64,
    pub debug_launch_agent: u64,
    pub adapters: Vec<serde_json::Value>,
    pub durations: Vec<serde_json::Value>,
}

use flux_agent::types::UserInput;

pub(in crate::model::factory) enum QueuedCommand {
    Send { uuid: String, input: UserInput },
    SetMode(String),
    SetModel(String),
    SetEffort(String),
}

use flux_agent::types::UserInput;

pub(in crate::model::factory) enum QueuedCommand {
    Send { uuid: String, input: UserInput },
    Rename(String),
}

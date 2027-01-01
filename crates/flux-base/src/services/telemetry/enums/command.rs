use super::super::Event;
pub(in crate::services::telemetry) enum Command {
    Event(u64, Event),
    Wake,
    Quit,
}

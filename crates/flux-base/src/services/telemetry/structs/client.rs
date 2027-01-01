use super::super::enums::command::Command;
use std::sync::{Arc, atomic::AtomicBool, mpsc::SyncSender};
pub(in crate::services::telemetry) struct Client {
    pub(in crate::services::telemetry) enabled: Arc<AtomicBool>,
    pub(in crate::services::telemetry) tx: SyncSender<Command>,
}

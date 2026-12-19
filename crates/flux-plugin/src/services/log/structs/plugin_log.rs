use std::sync::{Arc, Mutex};

use crate::services::log::Inner;

#[derive(Clone, Default)]
pub struct PluginLog(pub(in crate::services::log) Arc<Mutex<Inner>>);

//! The `service` interface (API 0.5): messages between the plugin's service and its windows.

use crate::api::bindings::flux::plugin::service;
use crate::runtime::{InstanceRole, State};

impl service::Host for State {
    fn is_service(&mut self) -> bool {
        self.host.role == InstanceRole::Service
    }

    fn send(&mut self, window: Option<u64>, message: String) -> Result<(), String> {
        let host = &self.host;
        if !host.entry.manifest.service {
            return Err("service.send: flux-plugin.toml doesn't say service = true".into());
        }
        match host.role {
            InstanceRole::Window(own) => crate::model::services::to_service(&host.id, own, message),
            InstanceRole::Service => crate::model::services::to_windows(&host.id, window, message),
        }
    }

    fn windows(&mut self) -> Vec<u64> {
        match self.host.role {
            InstanceRole::Service => crate::model::services::windows(&self.host.id),
            InstanceRole::Window(_) => Vec::new(),
        }
    }
}

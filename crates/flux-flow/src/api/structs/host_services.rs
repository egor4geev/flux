use std::sync::Arc;

use crate::api::{
    AgentDirectory, AgentRunner, Clock, FluxOpsHost, LimitsProvider, Notifier, PluginToolCaller,
    PowerProvider, RegionProvider,
};

/// Bundle of all host services injected into [`crate::engine::FlowEngine`].
#[derive(Clone)]
pub struct HostServices {
    pub clock: Arc<dyn Clock>,
    pub agents: Arc<dyn AgentDirectory>,
    pub limits: Arc<dyn LimitsProvider>,
    pub region: Arc<dyn RegionProvider>,
    pub power: Arc<dyn PowerProvider>,
    pub runner: Arc<dyn AgentRunner>,
    pub tools: Arc<dyn PluginToolCaller>,
    pub flux_ops: Arc<dyn FluxOpsHost>,
    pub notifier: Arc<dyn Notifier>,
}

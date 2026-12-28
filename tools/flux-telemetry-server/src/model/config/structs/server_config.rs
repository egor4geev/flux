use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

/// Runtime configuration for the telemetry server.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub(in crate::model::config) bind_addr: SocketAddr,
    pub(in crate::model::config) db_path: PathBuf,
    pub(in crate::model::config) stats_token: String,
    pub(in crate::model::config) raw_ttl_days: u32,
    pub(in crate::model::config) retention_interval: Duration,
    pub(in crate::model::config) rate_limit_rps: u32,
    pub(in crate::model::config) rate_limit_burst: u32,
    pub(in crate::model::config) install_rpm: u32,
}

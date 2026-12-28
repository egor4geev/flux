use std::env;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::super::structs::server_config::ServerConfig;

const DEFAULT_BIND: &str = "127.0.0.1:8787";
const DEFAULT_DB_PATH: &str = "./data/telemetry.db";
const DEFAULT_RAW_TTL_DAYS: u32 = 90;
const DEFAULT_RETENTION_INTERVAL_SECS: u64 = 3600;
const DEFAULT_RATE_LIMIT_RPS: u32 = 60;
const DEFAULT_RATE_LIMIT_BURST: u32 = 120;
const DEFAULT_INSTALL_RPM: u32 = 30;

impl ServerConfig {
    /// Creates a configuration directly for tests or embedded usage.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        bind_addr: SocketAddr,
        db_path: PathBuf,
        stats_token: String,
        raw_ttl_days: u32,
        retention_interval: Duration,
        rate_limit_rps: u32,
        rate_limit_burst: u32,
        install_rpm: u32,
    ) -> Result<Self, String> {
        if stats_token.trim().is_empty() {
            return Err("FLUX_TELEMETRY_STATS_TOKEN must not be empty".to_string());
        }
        if raw_ttl_days == 0 {
            return Err("FLUX_TELEMETRY_RAW_TTL_DAYS must be >= 1".to_string());
        }
        Ok(Self {
            bind_addr,
            db_path,
            stats_token,
            raw_ttl_days,
            retention_interval,
            rate_limit_rps: rate_limit_rps.max(1),
            rate_limit_burst: rate_limit_burst.max(1),
            install_rpm: install_rpm.max(1),
        })
    }

    /// Loads and validates server configuration from environment variables.
    ///
    /// Enforces loopback-only binding unless `FLUX_TELEMETRY_ALLOW_NON_LOOPBACK=1` is set
    /// (intended exclusively for internal container networks behind Caddy).
    pub fn from_env() -> Result<Self, String> {
        let bind_raw = env::var("FLUX_TELEMETRY_BIND").unwrap_or_else(|_| DEFAULT_BIND.to_string());
        let bind_addr: SocketAddr = bind_raw
            .parse()
            .map_err(|err| format!("invalid FLUX_TELEMETRY_BIND '{bind_raw}': {err}"))?;

        let allow_non_loopback = env::var("FLUX_TELEMETRY_ALLOW_NON_LOOPBACK")
            .map(|val| val == "1" || val.eq_ignore_ascii_case("true"))
            .unwrap_or(false);

        if !bind_addr.ip().is_loopback() && !allow_non_loopback {
            return Err(format!(
                "refusing to bind non-loopback address {bind_addr}; bind 127.0.0.1/::1 or set FLUX_TELEMETRY_ALLOW_NON_LOOPBACK=1"
            ));
        }

        let db_path = PathBuf::from(
            env::var("FLUX_TELEMETRY_DB_PATH").unwrap_or_else(|_| DEFAULT_DB_PATH.to_string()),
        );
        let stats_token = env::var("FLUX_TELEMETRY_STATS_TOKEN")
            .map_err(|_| "FLUX_TELEMETRY_STATS_TOKEN must be set".to_string())?;
        let raw_ttl_days = parse_env_u32("FLUX_TELEMETRY_RAW_TTL_DAYS", DEFAULT_RAW_TTL_DAYS)?;
        let retention_secs = parse_env_u64(
            "FLUX_TELEMETRY_RETENTION_INTERVAL_SECS",
            DEFAULT_RETENTION_INTERVAL_SECS,
        )?;
        let rate_limit_rps =
            parse_env_u32("FLUX_TELEMETRY_RATE_LIMIT_RPS", DEFAULT_RATE_LIMIT_RPS)?;
        let rate_limit_burst =
            parse_env_u32("FLUX_TELEMETRY_RATE_LIMIT_BURST", DEFAULT_RATE_LIMIT_BURST)?;
        let install_rpm = parse_env_u32("FLUX_TELEMETRY_INSTALL_RPM", DEFAULT_INSTALL_RPM)?;

        Self::new(
            bind_addr,
            db_path,
            stats_token,
            raw_ttl_days,
            Duration::from_secs(retention_secs.max(10)),
            rate_limit_rps,
            rate_limit_burst,
            install_rpm,
        )
    }

    pub fn bind_addr(&self) -> SocketAddr {
        self.bind_addr
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    pub fn stats_token(&self) -> &str {
        &self.stats_token
    }

    pub fn raw_ttl_days(&self) -> u32 {
        self.raw_ttl_days
    }

    pub fn retention_interval(&self) -> Duration {
        self.retention_interval
    }

    pub fn rate_limit_rps(&self) -> u32 {
        self.rate_limit_rps
    }

    pub fn rate_limit_burst(&self) -> u32 {
        self.rate_limit_burst
    }

    pub fn install_rpm(&self) -> u32 {
        self.install_rpm
    }
}

fn parse_env_u32(name: &str, default: u32) -> Result<u32, String> {
    match env::var(name) {
        Ok(raw) => raw
            .parse::<u32>()
            .map_err(|err| format!("invalid {name} '{raw}': {err}")),
        Err(_) => Ok(default),
    }
}

fn parse_env_u64(name: &str, default: u64) -> Result<u64, String> {
    match env::var(name) {
        Ok(raw) => raw
            .parse::<u64>()
            .map_err(|err| format!("invalid {name} '{raw}': {err}")),
        Err(_) => Ok(default),
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use std::path::PathBuf;
    use std::time::Duration;

    use super::ServerConfig;

    #[test]
    fn rejects_empty_stats_token_and_zero_ttl() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8787);
        assert!(ServerConfig::new(
            addr,
            PathBuf::from("test.db"),
            "   ".to_string(),
            90,
            Duration::from_secs(60),
            60,
            120,
            30,
        )
        .is_err());

        assert!(ServerConfig::new(
            addr,
            PathBuf::from("test.db"),
            "token".to_string(),
            0,
            Duration::from_secs(60),
            60,
            120,
            30,
        )
        .is_err());
    }
}

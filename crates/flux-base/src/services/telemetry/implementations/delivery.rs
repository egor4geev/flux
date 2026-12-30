use super::{super::Batch, guard, profile};
use flate2::{Compression, write::GzEncoder};
use std::{io::Write, time::Duration};
use ureq::tls::{RootCerts, TlsConfig};
use uuid::Uuid;

/// Retry on error. A permanent rejection consumes the batch without acknowledging it.
pub(super) fn send(url: &str, id: Uuid, batch: &Batch) -> Result<Option<String>, ()> {
    let system = profile::system();
    let json = serde_json::json!({
        "schema_version":2,
        "channel":batch.channel.unwrap_or_else(guard::channel),
        "batch_id":batch.batch_id,
        "install_id":id,
        "app_version":batch.app_version.as_deref().unwrap_or(env!("CARGO_PKG_VERSION")),
        "os":system.os,"arch":system.arch,
        "system_profile":system,"environment":profile::environment(),
        "events":batch.events
    })
    .to_string();
    if json.len() > 65536 {
        return Err(());
    }
    let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
    gzip.write_all(json.as_bytes()).map_err(|_| ())?;
    let body = gzip.finish().map_err(|_| ())?;
    if body.len() > 65536 {
        return Err(());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(5)))
        .build()
        .into();
    let status = agent
        .post(url)
        .header("Content-Type", "application/json")
        .header("Content-Encoding", "gzip")
        .send(body.as_slice())
        .map_err(|_| ())?
        .status();
    if status.is_success() {
        Ok(Some(json))
    } else if status.is_client_error() && !matches!(status.as_u16(), 408 | 429) {
        Ok(None)
    } else {
        Err(())
    }
}

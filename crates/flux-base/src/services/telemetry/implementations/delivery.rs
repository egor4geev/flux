use super::{super::Batch, guard, profile};
use flate2::{Compression, write::GzEncoder};
use std::{io::Write, time::Duration};
use ureq::tls::{RootCerts, TlsConfig};
use uuid::Uuid;

pub(super) fn send(url: &str, id: Uuid, batch: &Batch) -> Option<String> {
    let system = profile::system();
    let json=serde_json::json!({"schema_version":2,"channel":guard::channel(),"batch_id":batch.batch_id,"install_id":id,"app_version":env!("CARGO_PKG_VERSION"),"os":system.os,"arch":system.arch,"system_profile":system,"environment":profile::environment(),"events":batch.events}).to_string();
    if json.len() > 65536 {
        return None;
    }
    let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
    gzip.write_all(json.as_bytes()).ok()?;
    let body = gzip.finish().ok()?;
    if body.len() > 65536 {
        return None;
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(5)))
        .build()
        .into();
    agent
        .post(url)
        .header("Content-Type", "application/json")
        .header("Content-Encoding", "gzip")
        .send(body.as_slice())
        .ok()?
        .status()
        .is_success()
        .then_some(json)
}

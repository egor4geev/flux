use super::{
    super::{Batch, EnvironmentProfile},
    guard, profile,
};
use flate2::{Compression, write::GzEncoder};
use std::{io::Write, time::Duration};
use ureq::tls::{RootCerts, TlsConfig};
use uuid::Uuid;

/// Retry on error. A permanent rejection consumes the batch without acknowledging it.
pub(super) fn send(url: &str, id: Uuid, batch: &Batch) -> Result<Option<String>, ()> {
    send_from(profile::environment(), url, id, batch)
}

/// The receiver of 0.12.0-beta.1 rejects an environment without the size of a project, which isn't
/// known until one is opened. The events matter more: they go without the environment.
fn send_from(
    environment: EnvironmentProfile,
    url: &str,
    id: Uuid,
    batch: &Batch,
) -> Result<Option<String>, ()> {
    let measured = environment.project_files_bucket.is_some();
    match post(url, id, batch, Some(environment))? {
        None if !measured => post(url, id, batch, None),
        sent => Ok(sent),
    }
}

fn post(
    url: &str,
    id: Uuid,
    batch: &Batch,
    environment: Option<EnvironmentProfile>,
) -> Result<Option<String>, ()> {
    let system = profile::system();
    let json = serde_json::json!({
        "schema_version":2,
        "channel":batch.channel.unwrap_or_else(guard::channel),
        "batch_id":batch.batch_id,
        "install_id":id,
        "app_version":batch.app_version.as_deref().unwrap_or(env!("CARGO_PKG_VERSION")),
        "os":system.os,"arch":system.arch,
        "system_profile":system,"environment":environment,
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

#[cfg(test)]
mod tests {
    use super::super::client::tests::receive;
    use super::*;
    use crate::telemetry::{Event, Metric, ProjectFilesBucket};
    use std::net::TcpListener;

    /// What was sent in the end, and the environment of every packet on the way: the receiver
    /// answers with `statuses` one by one.
    fn sent(
        environment: EnvironmentProfile,
        statuses: &'static [&str],
    ) -> anyhow::Result<(Option<String>, Vec<serde_json::Value>)> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}/v1/events", listener.local_addr()?);
        let receiver = std::thread::spawn(move || {
            statuses
                .iter()
                .map(|status| {
                    let packet = receive(listener.try_clone()?, status)?;
                    let mut packet: serde_json::Value = serde_json::from_str(&packet)?;
                    Ok(packet["environment"].take())
                })
                .collect::<anyhow::Result<Vec<_>>>()
        });
        let event = Event {
            at: 1,
            kind: Metric::AppFirstLaunch,
            value: None,
            reason: None,
            provider: None,
            adapter: None,
        };
        let batch = Batch {
            batch_id: Uuid::new_v4(),
            events: vec![event],
            channel: None,
            app_version: None,
            local: true,
        };
        let sent = send_from(environment, &url, Uuid::new_v4(), &batch)
            .map_err(|()| anyhow::anyhow!("to be sent again"))?;
        let got = receiver.join().map_err(|_| anyhow::anyhow!("receiver"))??;
        Ok((sent, got))
    }

    #[test]
    fn events_go_without_an_environment_the_receiver_rejects() -> anyhow::Result<()> {
        let unknown = EnvironmentProfile::default;
        let (json, got) = sent(unknown(), &["400 Bad Request", "202 Accepted"])?;
        assert!(json.is_some_and(|json| json.contains("app_first_launch")));
        assert_eq!(got[0]["has_claude_cli"], false);
        assert!(got[1].is_null());
        // A receiver that takes it gets it at once.
        let (json, got) = sent(unknown(), &["202 Accepted"])?;
        assert!(json.is_some() && got[0].is_object());
        // Something else is wrong with the packet: it isn't worth another try.
        let rejected = &["400 Bad Request", "400 Bad Request"];
        assert_eq!(sent(unknown(), rejected)?.0, None);
        let mut measured = unknown();
        measured.project_files_bucket = Some(ProjectFilesBucket::Lt100);
        assert_eq!(sent(measured, &["400 Bad Request"])?.0, None);
        Ok(())
    }
}

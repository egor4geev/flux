use super::super::Batch;
use flate2::{Compression, write::GzEncoder};
use std::{io::Write, net::SocketAddr, time::Duration};
use uuid::Uuid;

// No DNS, proxy, redirects or non-loopback endpoints in the local trial.
pub(super) fn endpoint(value: &str) -> Option<String> {
    let addr = value.strip_prefix("http://")?.trim_end_matches('/');
    let addr = addr.strip_suffix("/v1/events").unwrap_or(addr);
    let addr = addr
        .strip_prefix("localhost:")
        .map_or_else(|| addr.to_owned(), |p| format!("127.0.0.1:{p}"));
    let socket: SocketAddr = addr.parse().ok()?;
    (socket.ip().is_loopback() && socket.port() != 0).then(|| format!("http://{socket}/v1/events"))
}

fn payload(id: Uuid, batch: &Batch) -> Option<Vec<u8>> {
    let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
    let json = serde_json::json!({"batch_id": batch.batch_id,"install_id":id,
 "app_version":env!("CARGO_PKG_VERSION"),"os":std::env::consts::OS,"arch":std::env::consts::ARCH,"events":batch.events});
    gzip.write_all(&serde_json::to_vec(&json).ok()?).ok()?;
    gzip.finish().ok()
}

pub(super) fn send(url: &str, id: Uuid, batch: &Batch) -> bool {
    let Some(body) = payload(id, batch) else {
        return false;
    };
    let client: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(2)))
        .build()
        .into();
    client
        .post(url)
        .header("Content-Type", "application/json")
        .header("Content-Encoding", "gzip")
        .send(body.as_slice())
        .is_ok_and(|r| r.status().is_success())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_only() {
        assert_eq!(
            endpoint("http://localhost:7000/").as_deref(),
            Some("http://127.0.0.1:7000/v1/events")
        );
        assert!(endpoint("http://[::1]:9999/v1/events").is_some());
        for bad in [
            "",
            "http://localhost:5@evil",
            "https://example.org",
            "http://192.168.1.1:5",
            "http://127.0.0.1:1/path",
            "http://127.0.0.1:8?token=x",
        ] {
            assert_eq!(endpoint(bad), None);
        }
    }
}

#[cfg(test)]
mod wire_tests {
    use super::*;
    use crate::telemetry::{Event, Metric};
    use std::io::Read;
    #[test]
    fn only_typed_fields_are_sent() {
        let batch = Batch {
            batch_id: Uuid::new_v4(),
            events: vec![Event {
                at: 123,
                kind: Metric::TimeBoard,
                value: None,
                provider: None,
                reason: None,
                adapter: None,
            }],
        };
        let id = Uuid::new_v4();
        let bytes = payload(id, &batch).unwrap();
        let mut text = String::new();
        flate2::read::GzDecoder::new(bytes.as_slice())
            .read_to_string(&mut text)
            .unwrap();
        let data: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(data.as_object().unwrap().len(), 6);
        assert_eq!(
            data["events"],
            serde_json::json!([{"at":123,"kind":"time_board"}])
        );
        assert_eq!(data["install_id"], id.to_string());
        assert!(
            serde_json::from_str::<Event>(r#"{"at":0,"kind":"crash","log":"private"}"#).is_err()
        );
        assert!(serde_json::from_str::<Event>(r#"{"at":0,"kind":"untrusted"}"#).is_err());
    }
}

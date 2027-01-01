use crate::membership::MembershipError::{
    self, BadAnswer, Offline, Server, Timeout, TooManyRequests, UnknownAddress, WrongCode,
};
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig};

const MAX_RESPONSE: u64 = 64 * 1024;

fn network_error(error: ureq::Error) -> MembershipError {
    match error {
        ureq::Error::Timeout(_) => Timeout,
        ureq::Error::Io(err) if err.kind() == std::io::ErrorKind::TimedOut => Timeout,
        ureq::Error::BodyExceedsLimit(_) | ureq::Error::Protocol(_) => BadAnswer,
        _ => Offline,
    }
}

fn check_status(status: u16, verifying: bool) -> Result<(), MembershipError> {
    match status {
        200 => Ok(()),
        404 => Err(UnknownAddress),
        429 => Err(TooManyRequests),
        400..=499 if verifying => Err(WrongCode),
        _ => Err(Server(status)),
    }
}

pub(super) fn post<T: serde::de::DeserializeOwned>(
    server: &str,
    step: &str,
    body: serde_json::Value,
) -> Result<T, MembershipError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    let mut response = agent
        .post(format!("{server}/api/beta/badge/{step}"))
        .header("Content-Type", "application/json")
        .send(body.to_string().as_bytes())
        .map_err(network_error)?;
    check_status(response.status().as_u16(), step == "verify")?;
    // ureq's limit is exclusive. Never decode more than MAX_RESPONSE bytes.
    let bytes = response
        .body_mut()
        .with_config()
        .limit(MAX_RESPONSE + 1)
        .read_to_vec()
        .map_err(network_error)?;
    serde_json::from_slice(&bytes).map_err(|_| BadAnswer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_timeouts_from_an_unreachable_server() {
        assert_eq!(
            network_error(ureq::Error::Timeout(ureq::Timeout::Global)),
            Timeout
        );
        assert_eq!(network_error(ureq::Error::HostNotFound), Offline);
    }
}

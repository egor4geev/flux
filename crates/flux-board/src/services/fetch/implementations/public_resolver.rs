use super::super::structs::public_resolver::PublicResolver;
use std::{net::IpAddr, time::Duration};
use ureq::{
    config::Config,
    http::Uri,
    tls::{RootCerts, TlsConfig, TlsProvider},
    unversioned::{
        resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver},
        transport::{DefaultConnector, NextTimeout},
    },
};

// Validate the addresses returned directly to the connector. Never perform a second DNS lookup.
impl Resolver for PublicResolver {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let addresses = DefaultResolver::default().resolve(uri, config, timeout)?;
        if addresses.is_empty() || addresses.iter().any(|a| a.port() != 443 || !public(a.ip())) {
            return Err(ureq::Error::HostNotFound);
        }
        Ok(addresses)
    }
}
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_documentation()
                || a == 0
                || a >= 224
                || (a == 100 && (64..=127).contains(&b))
                || (a == 198 && (18..=19).contains(&b))
                || (a == 192 && ((b == 0 && c == 0) || (b == 88 && c == 99))))
        }
        IpAddr::V6(v) => {
            let [a, b, ..] = v.segments();
            (0x2000..=0x3fff).contains(&a)
                && a != 0x2002
                && !(a == 0x2001 && (b <= 0x1ff || b == 0xdb8))
                && a != 0x3fff
        }
    }
}

impl crate::ApprovedGet {
    /// On the worker thread. Never forward cookies, user headers, credentials or redirects.
    pub fn read(self) -> Option<String> {
        let config = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .https_only(true)
            .timeout_global(Some(Duration::from_secs(8)))
            .tls_config(
                TlsConfig::builder()
                    .provider(TlsProvider::Rustls)
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .build();
        let agent = ureq::Agent::with_parts(config, DefaultConnector::new(), PublicResolver);
        let mut response = agent
            .get(&self.0)
            .header("Accept-Encoding", "identity")
            .call()
            .ok()?;
        let encoded = response.headers().get("content-encoding").is_some_and(|v| {
            v.to_str()
                .map(|s| !s.trim().eq_ignore_ascii_case("identity"))
                .unwrap_or(true)
        });
        if !response.status().is_success() || encoded {
            return None;
        }
        let body = response
            .body_mut()
            .with_config()
            .limit(32 * 1024)
            .read_to_vec()
            .ok()?;
        String::from_utf8(body).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_and_special_ranges() {
        for addr in [
            "127.0.0.1",
            "0.1.2.3",
            "10.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "192.168.3.2",
            "100.64.0.1",
            "192.0.2.1",
            "198.18.0.1",
            "224.1.2.3",
            "::1",
            "fc00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "64:ff9b::1",
            "2002::1",
            "2001:db8::1",
        ] {
            assert!(!public(addr.parse().unwrap()), "{addr}");
        }
        for addr in ["1.1.1.1", "2606:4700:4700::1111"] {
            assert!(public(addr.parse().unwrap()));
        }
    }
}

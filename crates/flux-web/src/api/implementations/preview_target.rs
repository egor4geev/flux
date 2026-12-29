use crate::PreviewTarget;

impl PreviewTarget {
    /// Require a literal loopback name and a user-selected port, even for port 80.
    /// Check the authority before URL normalization (no IP aliases or credentials).
    pub fn parse(address: &str) -> Option<Self> {
        let address = address.trim();
        if address.len() > 2048
            || address.contains(['\\', '#'])
            || address.chars().any(char::is_control)
        {
            return None;
        }
        let raw = address.strip_prefix("http://").unwrap_or(address);
        let authority = raw.split(['/', '?']).next()?;
        let (host, port) = authority.rsplit_once(':')?;
        let host = match host {
            "localhost" => "localhost",
            "127.0.0.1" => "127.0.0.1",
            "[::1]" => "[::1]",
            _ => return None,
        };
        let number = port.parse::<u16>().ok()?;
        if number == 0 || port != number.to_string() {
            return None;
        }
        let parsed = url::Url::parse(&format!("http://{raw}")).ok()?;
        let path = parsed[url::Position::BeforePath..].to_string();
        resource_path(&path)?;
        Some(Self {
            host,
            port: number,
            path,
        })
    }

    pub fn address(&self) -> String {
        format!("http://{}:{}{}", self.host, self.port, self.path)
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    /// Always construct the destination from the selected numeric loopback and port.
    /// Neither the system resolver nor a URL join can change the origin.
    pub(crate) fn destination(&self, path: &str, ipv6: bool) -> Option<String> {
        resource_path(path)?;
        let ip = match (self.host, ipv6) {
            ("[::1]" | "localhost", true) => "[::1]",
            ("127.0.0.1" | "localhost", false) => "127.0.0.1",
            _ => return None,
        };
        Some(format!("http://{ip}:{}{path}", self.port))
    }

    pub(crate) fn authority(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

fn resource_path(path: &str) -> Option<()> {
    (path.len() <= 4096
        && path.starts_with('/')
        && !path.starts_with("//")
        && !path.contains(['#', '\\'])
        && path.bytes().all(|b| b.is_ascii_graphic()))
    .then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_local_authorities() {
        for address in ["localhost:3000", "http://127.0.0.1:8080/a?a=1", "[::1]:80/"] {
            let target = PreviewTarget::parse(address).unwrap();
            assert_eq!(PreviewTarget::parse(&target.address()), Some(target));
        }
        for address in [
            "https://localhost:443",
            "localhost",
            "localhost:0",
            "localhost:65536",
            "localhost:001",
            "0.0.0.0:80",
            "127.1:80",
            "127.0.0.2:3000",
            "localHost.:80",
            "user@localhost:80",
            "localhost:80@other:80",
            "example.org:9000",
            "localhost:80//other",
            "localhost:80/\\foo",
            "localhost:3000/\nfoo",
            "[::ffff:127.0.0.1]:80",
            "localhost:80/#fragment",
        ] {
            assert!(PreviewTarget::parse(address).is_none(), "{address}");
        }
    }

    #[test]
    fn resource_cannot_change_host_or_port() {
        let target = PreviewTarget::parse("127.0.0.1:3000").unwrap();
        for path in [
            "//localhost:9000/x",
            "http://localhost:9000",
            "/a\r\nHost:b",
            "/\\host",
            "relative",
        ] {
            assert!(target.destination(path, false).is_none());
        }
        assert_eq!(
            target.destination("/app.js?v=3", false).unwrap(),
            "http://127.0.0.1:3000/app.js?v=3"
        );
        assert!(target.destination("/", true).is_none());
    }
}

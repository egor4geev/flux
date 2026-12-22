use crate::services::host::server::Head;

impl Head {
    pub(in crate::services::host::server) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header == name)
            .map(|(_, value)| value.trim())
    }

    /// Whether a comma-separated header lists `token` (`Connection: keep-alive, Upgrade`).
    pub(in crate::services::host::server) fn lists(&self, name: &str, token: &str) -> bool {
        self.headers
            .iter()
            .filter(|(header, _)| header == name)
            .flat_map(|(_, value)| value.split(','))
            .any(|item| item.trim().eq_ignore_ascii_case(token))
    }

    pub(in crate::services::host::server) fn keep_alive(&self) -> bool {
        if self.http11 {
            !self.lists("connection", "close")
        } else {
            self.lists("connection", "keep-alive")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_lists() {
        let head = Head {
            method: "GET".into(),
            target: "/".into(),
            http11: true,
            headers: vec![
                ("connection".into(), "keep-alive, Upgrade".into()),
                ("upgrade".into(), "websocket".into()),
            ],
        };
        assert!(head.lists("connection", "upgrade"));
        assert!(head.lists("upgrade", "WebSocket"));
        assert!(head.keep_alive());
        assert_eq!(head.header("upgrade"), Some("websocket"));
    }
}

use crate::{Document, PreviewResponse, PreviewTarget};
use std::time::Duration;

impl PreviewTarget {
    /// Load the entry point off the UI thread after a person confirms the address.
    pub fn load_document(&self) -> Result<Document, &'static str> {
        let response = self
            .read_resource(self.path())
            .ok_or("Local server unavailable")?;
        if response.media_type != "text/html" || !(200..300).contains(&response.status) {
            return Err("Expected an HTML page from the local server");
        }
        let html = String::from_utf8(response.bytes).map_err(|_| "Expected UTF-8")?;
        let mut document = Document::new(html, serde_json::Value::Null)?;
        document.preview = Some(self.clone());
        Ok(document)
    }

    /// Only call on a background worker. This is a new request with no ambient credentials.
    pub fn read_resource(&self, path: &str) -> Option<PreviewResponse> {
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(5)))
            .build()
            .new_agent();
        let mut response = [false, true]
            .into_iter()
            .filter_map(|v6| self.destination(path, v6))
            .find_map(|url| {
                agent
                    .get(&url)
                    .header("Host", self.authority())
                    .header("Accept-Encoding", "identity")
                    .call()
                    .ok()
            })?;
        let status = response.status();
        if status.is_redirection() || response.headers().contains_key("content-encoding") {
            return None;
        }
        let media_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(';').next())
            .map(str::trim)
            .filter(|s| {
                s.len() <= 100
                    && s.contains('/')
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"/.+-_".contains(&b))
            })
            .unwrap_or("application/octet-stream")
            .to_ascii_lowercase();
        let bytes = response
            .body_mut()
            .with_config()
            .limit(Document::MAX_HTML_BYTES as u64)
            .read_to_vec()
            .ok()?;
        Some(PreviewResponse {
            status: status.as_u16(),
            media_type,
            bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    fn request(reply: &'static str) -> Option<PreviewResponse> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let target = PreviewTarget::parse(&format!(
            "localhost:{}",
            listener.local_addr().unwrap().port()
        ))
        .unwrap();
        let host = target.authority();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let headers = BufReader::new(&socket)
                .lines()
                .map(Result::unwrap)
                .take_while(|line| !line.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
                .to_lowercase();
            assert!(headers.starts_with("get /test?q=1 http/1.1"));
            assert!(headers.contains(&format!("host: {host}")));
            assert!(!headers.contains("authorization:") && !headers.contains("cookie:"));
            socket.write_all(reply.as_bytes()).unwrap();
        });
        let result = target.read_resource("/test?q=1");
        server.join().unwrap();
        result
    }

    #[test]
    fn returns_status_without_forwarding_headers() {
        let result=request("HTTP/1.1 404 Not Found\r\nContent-Type: text/plain; charset=utf-8\r\nSet-Cookie: id=a\r\nContent-Length: 4\r\n\r\noops").unwrap();
        assert_eq!(result.status, 404);
        assert_eq!(result.media_type, "text/plain");
        assert_eq!(result.bytes, b"oops");
    }

    #[test]
    fn refuses_redirects_even_to_local_ports() {
        assert!(request("HTTP/1.1 302 Found\r\nLocation: http://localhost:8080/\r\nContent-Length: 0\r\n\r\n").is_none());
    }

    #[test]
    fn rejects_oversized_content() {
        assert!(request("HTTP/1.1 200 OK\r\nContent-Length: 99999999\r\n\r\n").is_none());
    }
}

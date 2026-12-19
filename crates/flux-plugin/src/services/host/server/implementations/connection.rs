use std::io::{ErrorKind, Read, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use tungstenite::protocol::{Role, WebSocket};

use crate::api::bindings::flux::plugin::server;
use crate::api::events::Event;
use crate::log::Level;
use crate::services::host::server::{
    ANSWER_TIMEOUT, Answer, Connection, Head, Part, Refusal, TICK, path_of, serve_websocket,
};

/// The largest head of a request (the request line and the headers).
const MAX_HEAD: usize = 64 << 10;

/// The largest body of a request.
const MAX_BODY: usize = 16 << 20;

/// A connection without a request for this long is closed.
const IDLE: Duration = Duration::from_secs(30);

impl Connection {
    pub(in crate::services::host::server) fn serve(mut self) {
        loop {
            let head = match self.read_head() {
                Ok(Some(head)) => head,
                Ok(None) => return,
                Err(Refusal(status)) => return self.refuse(status),
            };
            let port = self.shared.port;
            let host = head.header("host").unwrap_or_default().to_ascii_lowercase();
            if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
                self.shared.log(
                    Level::Warn,
                    &format!(
                        "Server: {} {} refused: Host \"{host}\" isn't the server's own",
                        head.method,
                        path_of(&head.target)
                    ),
                );
                return self.refuse(403);
            }
            if head.method == "GET" && head.lists("upgrade", "websocket") {
                return self.websocket(head);
            }
            let body = match self.read_body(&head) {
                Ok(body) => body,
                Err(Refusal(status)) => return self.refuse(status),
            };
            let started = Instant::now();
            let id = self.shared.next_id();
            let (answer, receiver) = mpsc::channel();
            self.shared.pending.lock().unwrap().insert(id, answer);
            let request = server::ServerRequest {
                id,
                method: head.method.clone(),
                path: head.target.clone(),
                headers: head.headers.clone(),
                body,
            };
            if !self.shared.events.send(Event::ServerRequest(request)) {
                self.shared.pending.lock().unwrap().remove(&id);
                return self.refuse(503);
            }
            let answer = receiver.recv_timeout(ANSWER_TIMEOUT);
            self.shared.pending.lock().unwrap().remove(&id);
            let line = format!("Server: {} {}", head.method, path_of(&head.target));
            match answer {
                Ok(Answer::Whole(response)) => {
                    self.shared.log(
                        Level::Debug,
                        &format!(
                            "{line} → {} · {} ms",
                            response.status,
                            started.elapsed().as_millis()
                        ),
                    );
                    let keep_alive = head.keep_alive() && !self.shared.stopped();
                    let body = if head.method == "HEAD" {
                        &[][..]
                    } else {
                        &response.body[..]
                    };
                    let written = self.write_head(
                        response.status,
                        &response.headers,
                        &[
                            ("Content-Length", &response.body.len().to_string()),
                            (
                                "Connection",
                                if keep_alive { "keep-alive" } else { "close" },
                            ),
                        ],
                    );
                    if written
                        .and_then(|()| self.stream.write_all(body))
                        .and_then(|()| self.stream.flush())
                        .is_err()
                        || !keep_alive
                    {
                        return;
                    }
                }
                Ok(Answer::Stream {
                    status,
                    headers,
                    parts,
                }) => {
                    self.shared
                        .log(Level::Debug, &format!("{line} → {status} · stream"));
                    return self.stream(id, status, &headers, parts);
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.shared.log(
                        Level::Warn,
                        &format!("{line}: no answer in {} s → 504", ANSWER_TIMEOUT.as_secs()),
                    );
                    return self.refuse(504);
                }
                // The server stopped, or the plugin did.
                Err(RecvTimeoutError::Disconnected) => return self.refuse(503),
            }
        }
    }

    /// Reads the next request's head; none when the client closed the connection (or stayed
    /// silent too long) between requests.
    fn read_head(&mut self) -> Result<Option<Head>, Refusal> {
        let _ = self.stream.set_read_timeout(Some(IDLE));
        loop {
            if !self.buffer.is_empty() {
                let mut headers = [httparse::EMPTY_HEADER; 100];
                let mut request = httparse::Request::new(&mut headers);
                match request.parse(&self.buffer) {
                    Ok(httparse::Status::Complete(length)) => {
                        let head = Head {
                            method: request.method.unwrap_or_default().to_string(),
                            target: request.path.unwrap_or_default().to_string(),
                            http11: request.version == Some(1),
                            headers: request
                                .headers
                                .iter()
                                .map(|header| {
                                    (
                                        header.name.to_ascii_lowercase(),
                                        String::from_utf8_lossy(header.value).into_owned(),
                                    )
                                })
                                .collect(),
                        };
                        self.buffer.drain(..length);
                        return Ok(Some(head));
                    }
                    Ok(httparse::Status::Partial) if self.buffer.len() > MAX_HEAD => {
                        return Err(Refusal(431));
                    }
                    Ok(httparse::Status::Partial) => {}
                    Err(httparse::Error::TooManyHeaders) => return Err(Refusal(431)),
                    Err(_) => return Err(Refusal(400)),
                }
            }
            match self.fill() {
                Ok(0) if self.buffer.is_empty() => return Ok(None),
                Ok(0) => return Err(Refusal(400)),
                Ok(_) => {}
                Err(_) if self.buffer.is_empty() => return Ok(None),
                Err(_) => return Err(Refusal(408)),
            }
        }
    }

    /// Reads more bytes into the buffer: how many (0 — the client closed the connection).
    fn fill(&mut self) -> std::io::Result<usize> {
        let mut chunk = [0; 16 << 10];
        let read = self.stream.read(&mut chunk)?;
        self.buffer.extend_from_slice(&chunk[..read]);
        Ok(read)
    }

    /// The body: `Content-Length` bytes, or `chunked` ones; nothing without either.
    fn read_body(&mut self, head: &Head) -> Result<Vec<u8>, Refusal> {
        let chunked = head.lists("transfer-encoding", "chunked");
        let length = match head.header("content-length") {
            Some(length) if !chunked => Some(length.parse::<usize>().map_err(|_| Refusal(400))?),
            _ => None,
        };
        if length.is_some_and(|length| length > MAX_BODY) {
            return Err(Refusal(413));
        }
        if (chunked || length.is_some_and(|length| length > 0))
            && head.lists("expect", "100-continue")
        {
            let _ = self.stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
        }
        if chunked {
            return self.read_chunked();
        }
        let Some(length) = length else {
            return Ok(Vec::new());
        };
        while self.buffer.len() < length {
            match self.fill() {
                Ok(0) | Err(_) => return Err(Refusal(400)),
                Ok(_) => {}
            }
        }
        Ok(self.buffer.drain(..length).collect())
    }

    fn read_chunked(&mut self) -> Result<Vec<u8>, Refusal> {
        let mut body = Vec::new();
        loop {
            let line = self.read_line()?;
            let size = line.split(';').next().unwrap_or_default().trim();
            let size = usize::from_str_radix(size, 16).map_err(|_| Refusal(400))?;
            if body.len() + size > MAX_BODY {
                return Err(Refusal(413));
            }
            if size == 0 {
                // Trailers, then the empty line.
                while !self.read_line()?.is_empty() {}
                return Ok(body);
            }
            while self.buffer.len() < size + 2 {
                match self.fill() {
                    Ok(0) | Err(_) => return Err(Refusal(400)),
                    Ok(_) => {}
                }
            }
            body.extend(self.buffer.drain(..size));
            self.buffer.drain(..2);
        }
    }

    /// A line of a chunked body, without its CRLF.
    fn read_line(&mut self) -> Result<String, Refusal> {
        loop {
            if let Some(end) = self.buffer.windows(2).position(|pair| pair == b"\r\n") {
                let line = String::from_utf8_lossy(&self.buffer[..end]).into_owned();
                self.buffer.drain(..end + 2);
                return Ok(line);
            }
            if self.buffer.len() > MAX_HEAD {
                return Err(Refusal(400));
            }
            match self.fill() {
                Ok(0) | Err(_) => return Err(Refusal(400)),
                Ok(_) => {}
            }
        }
    }

    /// The status line and the headers: the plugin's (but those of the framing, which are
    /// Flux's), then `own`.
    fn write_head(
        &mut self,
        status: u16,
        headers: &[(String, String)],
        own: &[(&str, &str)],
    ) -> std::io::Result<()> {
        let status = if (100..=999).contains(&status) {
            status
        } else {
            500
        };
        let reason = ureq::http::StatusCode::from_u16(status)
            .ok()
            .and_then(|code| code.canonical_reason())
            .unwrap_or("");
        let mut head = format!("HTTP/1.1 {status} {reason}\r\n");
        for (name, value) in headers {
            let framing = ["content-length", "transfer-encoding", "connection"]
                .iter()
                .any(|own| name.eq_ignore_ascii_case(own));
            let broken =
                name.is_empty() || name.contains(['\r', '\n', ':']) || value.contains(['\r', '\n']);
            if !framing && !broken {
                head.push_str(&format!("{name}: {value}\r\n"));
            }
        }
        for (name, value) in own {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        self.stream.write_all(head.as_bytes())
    }

    /// A short answer of the server's own, and the end of the connection.
    fn refuse(&mut self, status: u16) {
        let reason = ureq::http::StatusCode::from_u16(status)
            .ok()
            .and_then(|code| code.canonical_reason())
            .unwrap_or("Error");
        let body = format!("{status} {reason}\n");
        let _ = self.write_head(
            status,
            &[("Content-Type".into(), "text/plain; charset=utf-8".into())],
            &[
                ("Content-Length", &body.len().to_string()),
                ("Connection", "close"),
            ],
        );
        let _ = self.stream.write_all(body.as_bytes());
        let _ = self.stream.flush();
    }

    /// A streamed answer: chunks as the plugin sends them, until it ends the stream, the client
    /// goes away (`stream-closed`) or the server stops.
    fn stream(
        &mut self,
        id: u64,
        status: u16,
        headers: &[(String, String)],
        parts: Receiver<Part>,
    ) {
        let written = self.write_head(
            status,
            headers,
            &[("Transfer-Encoding", "chunked"), ("Connection", "close")],
        );
        let mut gone = written.and_then(|()| self.stream.flush()).is_err();
        while !gone {
            match parts.recv_timeout(TICK) {
                Ok(Part::Chunk(chunk)) if chunk.is_empty() => {}
                Ok(Part::Chunk(chunk)) => {
                    let frame = format!("{:x}\r\n", chunk.len());
                    gone = self
                        .stream
                        .write_all(frame.as_bytes())
                        .and_then(|()| self.stream.write_all(&chunk))
                        .and_then(|()| self.stream.write_all(b"\r\n"))
                        .and_then(|()| self.stream.flush())
                        .is_err();
                }
                Ok(Part::End) | Err(RecvTimeoutError::Disconnected) => {
                    let _ = self.stream.write_all(b"0\r\n\r\n");
                    let _ = self.stream.flush();
                    return;
                }
                Err(RecvTimeoutError::Timeout) if self.shared.stopped() => return,
                Err(RecvTimeoutError::Timeout) => gone = self.client_gone(),
            }
        }
        // The client went away while the plugin still streamed.
        if self.shared.streams.lock().unwrap().remove(&id).is_some() {
            self.shared.events.send(Event::StreamClosed(id));
        }
    }

    /// Whether the client closed the connection: a read that wouldn't block finds its end.
    fn client_gone(&mut self) -> bool {
        if self.stream.set_nonblocking(true).is_err() {
            return true;
        }
        let mut byte = [0];
        let gone = match self.stream.peek(&mut byte) {
            Ok(0) => true,
            Ok(_) => false,
            Err(err) => err.kind() != ErrorKind::WouldBlock,
        };
        let _ = self.stream.set_nonblocking(false);
        gone
    }

    /// Answers the upgrade, then serves the WebSocket connection until either side closes it.
    fn websocket(mut self, head: Head) {
        let key = head.header("sec-websocket-key").map(str::to_string);
        let (Some(key), Some("13")) = (key, head.header("sec-websocket-version")) else {
            let _ = self.write_head(
                426,
                &[("Sec-WebSocket-Version".into(), "13".into())],
                &[("Content-Length", "0"), ("Connection", "close")],
            );
            return;
        };
        let accept = tungstenite::handshake::derive_accept_key(key.as_bytes());
        let answer = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Accept: {accept}\r\n\r\n"
        );
        if self
            .stream
            .write_all(answer.as_bytes())
            .and_then(|()| self.stream.flush())
            .is_err()
        {
            return;
        }
        let _ = self.stream.set_read_timeout(Some(TICK));
        let shared = self.shared.clone();
        let leftover = std::mem::take(&mut self.buffer);
        let mut socket = WebSocket::from_partially_read(self.stream, leftover, Role::Server, None);
        let connection = shared.next_id();
        let (outgoing, messages) = mpsc::channel();
        shared.sockets.lock().unwrap().insert(connection, outgoing);
        shared.log(
            Level::Debug,
            &format!("Server: WebSocket {} opened", path_of(&head.target)),
        );
        shared.events.send(Event::WsOpened(server::WsOpen {
            connection,
            path: head.target,
            headers: head.headers,
        }));
        serve_websocket(&mut socket, connection, &messages, &shared);
        shared.sockets.lock().unwrap().remove(&connection);
        shared.events.send(Event::WsClosed(connection));
    }
}

use super::super::{Link, Packet};
use serde_json::{Value, json};
use std::io::{self, BufReader, Read, Write};
use std::sync::mpsc::{SyncSender, channel};
use std::{
    net::{Shutdown, TcpStream},
    thread,
};

impl Link {
    pub(crate) fn open(
        peer: u64,
        reader: impl Read + Send + 'static,
        mut writer: impl Write + Send + 'static,
        socket: Option<TcpStream>,
        inbox: SyncSender<Packet>,
    ) -> io::Result<Self> {
        let actor = thread::current();
        let (tx, rx) = channel::<Vec<u8>>();
        thread::Builder::new()
            .name("dap-writer".into())
            .spawn(move || {
                for bytes in rx {
                    if writer
                        .write_all(&bytes)
                        .and_then(|_| writer.flush())
                        .is_err()
                    {
                        break;
                    }
                }
            })?;
        thread::Builder::new()
            .name("dap-reader".into())
            .spawn(move || {
                let mut reader = BufReader::new(reader);
                while let Ok(Some(bytes)) = flux_lsp::read_message(&mut reader) {
                    let Ok(message) = serde_json::from_slice::<Value>(&bytes) else {
                        eprintln!("flux-dap: invalid JSON");
                        continue;
                    };
                    let valid = match message["type"].as_str() {
                        Some("response") => {
                            message["request_seq"].is_u64() && message["success"].is_boolean()
                        }
                        Some("event") => message["event"].is_string(),
                        Some("request") => {
                            message["command"].is_string() && message["seq"].is_number()
                        }
                        _ => false,
                    };
                    if !valid {
                        eprintln!("flux-dap: invalid envelope");
                        continue;
                    }
                    if inbox
                        .send(Packet {
                            peer,
                            message: Some(message),
                        })
                        .is_err()
                    {
                        return;
                    }
                    actor.unpark();
                }
                let _ = inbox.send(Packet {
                    peer,
                    message: None,
                });
                actor.unpark();
            })?;
        Ok(Self {
            writer: tx,
            socket,
            seq: 0,
        })
    }

    /// Nothing more will be asked: an adapter that waits for the next one may go.
    pub(crate) fn hang_up(&self) {
        if let Some(socket) = &self.socket {
            let _ = socket.shutdown(Shutdown::Write);
        }
    }

    fn send(&mut self, mut message: Value) -> u64 {
        self.seq += 1;
        message["seq"] = json!(self.seq);
        let _ = self
            .writer
            .send(flux_lsp::frame(message.to_string().as_bytes()));
        self.seq
    }
    pub(crate) fn request(&mut self, command: &str, args: Value) -> u64 {
        self.send(json!({"type":"request","command":command,"arguments":args}))
    }
    pub(crate) fn answer(&mut self, request: &Value, success: bool) {
        let mut response = json!({"type":"response","command":request["command"],"request_seq":request["seq"],"success":success});
        if !success {
            response["message"] = json!(if request["command"] == "runInTerminal" {
                "Launching in a terminal is unavailable. Use the internal console."
            } else {
                "This client does not support the requested operation"
            });
        }
        self.send(response);
    }
}
impl Drop for Link {
    fn drop(&mut self) {
        if let Some(socket) = &self.socket {
            let _ = socket.shutdown(Shutdown::Both);
        }
    }
}

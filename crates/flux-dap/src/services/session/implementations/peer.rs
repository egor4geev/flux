use super::super::{Adapter, Motion, Peer, Request, World};
use super::{inspection, points};
use crate::{
    api::*,
    services::wire::{self, Packet},
};
use serde_json::{Value, json};
use std::{
    sync::mpsc::SyncSender,
    time::{Duration, Instant},
};

/// The program waits for its breakpoints to be set, but not longer than this.
pub(in crate::services::session) const POINTS_GRACE: Duration = Duration::from_secs(2);

/// What the console says then; the panel knows the phrase (`core_words.rs` of the window).
const POINTS_UNANSWERED: &str = "The debugger hasn't confirmed the breakpoints in 2 seconds: the program goes on, and may pass them";

impl Peer {
    pub(in crate::services::session) fn open(
        id: u64,
        launch: &DebugLaunch,
        start: StartKind,
        args: Value,
        world: &World,
        tx: SyncSender<Packet>,
    ) -> Result<Self, DebugError> {
        let connect = if id != 0 && args["connect"].is_object() {
            use std::net::ToSocketAddrs;
            let host = args["connect"]["host"].as_str().unwrap_or("127.0.0.1");
            let port = args["connect"]["port"]
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())
                .ok_or_else(|| DebugError::Refused("Missing child adapter port".into()))?;
            Some(
                (host, port)
                    .to_socket_addrs()
                    .map_err(|e| DebugError::Spawn(e.to_string()))?
                    .min_by_key(|addr| addr.is_ipv6())
                    .ok_or_else(|| DebugError::Refused("Unknown child adapter host".into()))?,
            )
        } else {
            None
        };
        let (adapter, link) = Adapter::connect(id, launch, &world.control, tx, connect)?;
        let name = args["name"]
            .as_str()
            .map(|s| wire::limit(s, 1024))
            .unwrap_or_else(|| launch.adapter.clone());
        let mut peer = Self {
            id,
            link,
            adapter,
            start,
            args,
            name,
            page_url: None,
            caps: Value::Null,
            ready: false,
            configured: false,
            launched: false,
            running: false,
            pending: Default::default(),
            points: Default::default(),
            motion: None,
            threads: Default::default(),
            frames: Default::default(),
            variables: Default::default(),
            output_refs: Default::default(),
            group: 0,
            partial: false,
            url_text: String::new(),
            pause: None,
            revision: 0,
            process_seen: false,
            latest_threads: 0,
            ended: None,
            terminated: false,
            exited: false,
            code: None,
            closed: false,
            error: None,
        };
        let client = json!({
            "clientID": "flux",
            "adapterID": launch.adapter,
            "linesStartAt1": true,
            "columnsStartAt1": true,
            "pathFormat": "path",
            "supportsVariableType": true,
            "supportsVariablePaging": true,
            "supportsInvalidatedEvent": true,
            "supportsStartDebuggingRequest": true,
            "supportsRunInTerminalRequest": false
        });
        peer.ask("initialize", client, Request::Initialize);
        Ok(peer)
    }

    pub(in crate::services::session) fn ask(
        &mut self,
        command: &str,
        args: Value,
        request: Request,
    ) -> u64 {
        let seq = self.link.request(command, args);
        let timeout = match request {
            Request::Launch => None,
            Request::Initialize => Some(15),
            // As long as an agent waits for a value.
            Request::Evaluate(..) => Some(30),
            Request::Disconnect | Request::Terminate => Some(2),
            _ => Some(10),
        };
        if matches!(request, Request::Threads) {
            self.latest_threads = seq
        }
        self.pending.insert(
            seq,
            (
                request,
                timeout.map(|s| Instant::now() + Duration::from_secs(s)),
            ),
        );
        seq
    }
    /// Lets the program go on, once the breakpoints it was given are set: js-debug is still at them
    /// when it takes the next request, and the program would pass their lines.
    ///
    /// An adapter that says nothing about them for [`POINTS_GRACE`] doesn't keep the program.
    pub(in crate::services::session) fn go(&mut self, world: &mut World) {
        let mut pending = self.pending.values();
        let unanswered = pending.any(|(request, _)| matches!(request, Request::Points(..)));
        let ready = |motion: &mut Motion| !unanswered || motion.asked.elapsed() >= POINTS_GRACE;
        let Some(motion) = self.motion.take_if(ready) else {
            return;
        };
        if !self.threads.contains_key(&motion.thread) {
            return;
        }
        if unanswered {
            world.error(POINTS_UNANSWERED.into());
        }
        let request = Request::Resume(motion.thread, self.revision);
        self.ask(motion.verb, json!({"threadId":motion.thread}), request);
    }
    pub(in crate::services::session) fn exceptions(&mut self, world: &World) {
        let caps = wire::capabilities(&self.caps);
        if caps.exceptions.is_empty() && self.caps["supportsConfigurationDoneRequest"] == true {
            return;
        }
        let filters = world.filters.clone().unwrap_or_else(|| {
            caps.exceptions
                .into_iter()
                .filter(|f| f.on)
                .map(|f| f.id)
                .collect()
        });
        self.ask(
            "setExceptionBreakpoints",
            json!({"filters":filters}),
            Request::Exceptions,
        );
    }
    fn configure(&mut self, world: &mut World) {
        if self.ready || self.caps.is_null() {
            return;
        }
        self.ready = true;
        points::sync(self, world);
        self.exceptions(world);
        if self.caps["supportsConfigurationDoneRequest"] == true {
            self.ask("configurationDone", json!({}), Request::Configure);
        } else {
            self.configured = true;
        }
    }

    pub(in crate::services::session) fn receive(&mut self, world: &mut World, msg: Value) {
        let body = &msg["body"];
        match msg["type"].as_str() {
            Some("request") => {
                let args = &msg["arguments"];
                let valid = msg["command"] == "startDebugging"
                    && args["configuration"].is_object()
                    && matches!(args["request"].as_str(), Some("launch" | "attach"));
                self.link.answer(&msg, valid);
                if valid {
                    world.children.push((
                        if args["request"] == "attach" {
                            StartKind::Attach
                        } else {
                            StartKind::Launch
                        },
                        args["configuration"].clone(),
                        self.page_url.clone(),
                    ))
                }
            }
            Some("response") => {
                if let Some(seq) = msg["request_seq"].as_u64()
                    && let Some((request, _)) = self.pending.remove(&seq)
                {
                    let error = (msg["success"] != true).then(|| wire::reason(&msg));
                    self.reply(world, seq, request, body, error);
                }
            }
            Some("event") => match msg["event"].as_str() {
                Some("initialized") => self.configure(world),
                Some("breakpoint") => self.points.changed(world, self.id, body),
                Some("stopped") => inspection::stopped(self, world, body),
                Some("continued") => {
                    inspection::resume(self, world, body["threadId"].as_i64(), body)
                }
                Some("invalidated") => inspection::invalidate(self, world),
                Some("thread") => {
                    self.ask("threads", json!({}), Request::Threads);
                }
                Some("process") => {
                    self.process_seen = true;
                    if let Some(name) = body["name"].as_str().filter(|s| !s.is_empty())
                        && name != "about:blank"
                        && name != self.name
                    {
                        self.name = wire::limit(name, 1024);
                        if !self.threads.is_empty()
                            && self.pause.as_ref().is_none_or(|p| p.reported)
                        {
                            world.publish(self)
                        }
                    }
                }
                Some("output") => inspection::output(self, world, body),
                Some("terminated" | "exited") => self.end(&msg),
                _ => {}
            },
            _ => {}
        }
        if self.configured && self.launched && !self.running && self.ended.is_none() {
            self.running = true;
            if self.pause.is_none()
                && !world.running
                && !world.threads.values().flatten().any(|t| t.stop.is_some())
            {
                world.status()
            }
            self.ask("threads", json!({}), Request::Threads);
        }
    }
    /// Why nobody answers any more.
    pub(in crate::services::session) fn lost(&self) -> DebugError {
        self.adapter
            .as_ref()
            .map_or_else(|| DebugError::Lost(String::new()), |it| it.lost())
    }

    pub(in crate::services::session) fn end(&mut self, msg: &Value) {
        self.terminated |= msg["event"] == "terminated";
        self.exited |= msg["event"] == "exited";
        let body = &msg["body"];
        if self.ended.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(300) {
            return;
        }
        if let Some(code) = body["exitCode"].as_i64() {
            self.code = code.try_into().ok()
        }
    }

    fn reply(
        &mut self,
        world: &mut World,
        seq: u64,
        req: Request,
        body: &Value,
        error: Option<String>,
    ) {
        match req {
            Request::Initialize | Request::Launch | Request::Configure => {
                if let Some(reason) = error {
                    self.error = Some(DebugError::Refused(reason));
                    return;
                }
                match req {
                    Request::Initialize => {
                        self.caps = if body.is_object() {
                            body.clone()
                        } else {
                            json!({})
                        };
                        if self.id == 0 {
                            world
                                .events
                                .push(DebugEvent::Capabilities(wire::capabilities(&self.caps)))
                        }
                        let command = if self.start == StartKind::Launch {
                            "launch"
                        } else {
                            "attach"
                        };
                        let args = self.args.take();
                        self.ask(command, args, Request::Launch);
                    }
                    Request::Launch => self.launched = true,
                    _ => self.configured = true,
                }
            }
            Request::Points(path, sent) => {
                if self.points.latest.get(&path) == Some(&seq) {
                    self.points.response(world, self.id, sent, body, error)
                }
            }
            Request::Threads if seq != self.latest_threads => {}
            other => inspection::response(self, world, other, body, error),
        }
    }
    pub(in crate::services::session) fn tick(&mut self, world: &mut World) {
        let now = Instant::now();
        let expired: Vec<_> = self
            .pending
            .iter()
            .filter(|(_, (_, at))| at.is_some_and(|at| at <= now))
            .map(|(seq, _)| *seq)
            .collect();
        for seq in expired {
            if let Some((request, _)) = self.pending.remove(&seq) {
                match request {
                    Request::Initialize => {
                        self.error = Some(DebugError::Silent("initialize".into()))
                    }
                    Request::Configure => {
                        self.error = Some(DebugError::Silent("configurationDone".into()))
                    }
                    _ => self.reply(
                        world,
                        seq,
                        request,
                        &Value::Null,
                        Some("Request timed out".into()),
                    ),
                }
            }
        }
        self.go(world);
        inspection::publish(self, world);
    }
}

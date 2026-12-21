//! The `http` interface: requests, waited for or started in the background.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crate::api::bindings::flux::plugin::http;
use crate::api::events::Event;
use crate::runtime::State;
use crate::services::host::http::{
    Failure, Line, Stream, call, failure, header_list, prepare, secret_values, with_cancel,
};

/// The largest body `fetch` takes (1 MB in tests); `start` streams any size.
const MAX_BODY: u64 = if cfg!(test) { 1 << 20 } else { 64 << 20 };

impl http::Host for State {
    fn fetch(&mut self, request: http::Request) -> Result<http::Response, http::HttpError> {
        let started = Instant::now();
        let result = self.fetch_now(request);
        self.host.waited += started.elapsed();
        result
    }

    fn start(&mut self, request: http::Request) -> u64 {
        let id = self.host.next_id();
        let host = &mut self.host;
        let line = Line::of(&request).hiding(&secret_values(&host.id));
        let prepared = match prepare(request, &host.entry.manifest.permissions) {
            Ok(prepared) => prepared,
            Err(err) => {
                line.write(&host.log, &host.signal, None, Some(&err), 0, None);
                host.events.send(Event::HttpDone((id, Err(err))));
                return id;
            }
        };
        let cancel = Arc::new(AtomicBool::new(false));
        host.requests
            .active
            .lock()
            .unwrap()
            .insert(id, cancel.clone());
        let stream = Stream {
            id,
            agent: host.requests.agent(),
            permissions: host.entry.manifest.permissions.clone(),
            events: host.events.clone(),
            log: host.log.clone(),
            signal: host.signal.clone(),
            active: host.requests.active.clone(),
            cancel,
            line,
        };
        let spawned = std::thread::Builder::new()
            .name(format!("plugin {} request", host.id))
            .spawn(move || stream.run(prepared));
        if let Err(err) = spawned {
            host.requests.active.lock().unwrap().remove(&id);
            let err = http::HttpError::Connection(format!("Couldn't start a thread: {err}"));
            host.events.send(Event::HttpDone((id, Err(err))));
        }
        id
    }

    fn cancel(&mut self, request: u64) {
        if let Some(cancel) = self.host.requests.active.lock().unwrap().get(&request) {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl State {
    fn fetch_now(&mut self, request: http::Request) -> Result<http::Response, http::HttpError> {
        let host = &mut self.host;
        let line = Line::of(&request).hiding(&secret_values(&host.id));
        let started = Instant::now();
        let result = (|| {
            let prepared = prepare(request, &host.entry.manifest.permissions)?;
            let agent = host.requests.agent();
            // Waits on the plugin's thread: the instance's stop cancels it.
            let cancel = host.cancel.clone();
            with_cancel(cancel.clone(), || {
                let deadline = started + prepared.timeout;
                let (response, _) = call(
                    &agent,
                    prepared,
                    &host.entry.manifest.permissions,
                    deadline,
                    false,
                )
                .map_err(|err| failure(err, &cancel))?;
                let (parts, mut body) = response.into_parts();
                let body = body
                    .with_config()
                    .limit(MAX_BODY)
                    .read_to_vec()
                    .map_err(|err| failure(Failure::Ureq(err), &cancel))?;
                Ok(http::Response {
                    status: parts.status.as_u16(),
                    headers: header_list(&parts.headers),
                    body,
                })
            })
        })();
        let (status, size) = match &result {
            Ok(response) => (Some(response.status), response.body.len()),
            Err(_) => (None, 0),
        };
        line.write(
            &host.log,
            &host.signal,
            status,
            result.as_ref().err(),
            size,
            Some(started.elapsed()),
        );
        result
    }
}

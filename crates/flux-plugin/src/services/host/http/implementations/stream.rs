use std::io::Read;
use std::sync::atomic::Ordering;
use std::time::Instant;

use crate::api::bindings::flux::plugin::http;
use crate::api::events::Event;
use crate::services::host::http::{
    Failure, Prepared, Stream, call, failure, header_list, with_cancel,
};

/// The largest chunk of a body in one `http-body` event.
const CHUNK: usize = 64 << 10;

impl Stream {
    pub(in crate::services::host::http) fn run(self, prepared: Prepared) {
        let started = Instant::now();
        let mut status = None;
        let mut size = 0;
        let result = with_cancel(self.cancel.clone(), || {
            let deadline = started + prepared.timeout;
            let (response, _) = call(&self.agent, prepared, &self.permissions, deadline, true)
                .map_err(|err| failure(err, &self.cancel))?;
            let (parts, body) = response.into_parts();
            status = Some(parts.status.as_u16());
            let head = http::ResponseHead {
                request: self.id,
                status: parts.status.as_u16(),
                headers: header_list(&parts.headers),
            };
            if !self.events.send(Event::HttpResponse(head)) {
                // The plugin is gone: nobody to tell.
                return Err(http::HttpError::Cancelled);
            }
            let mut reader = body.into_reader();
            let mut buffer = vec![0; CHUNK];
            loop {
                if self.cancel.load(Ordering::Relaxed) {
                    return Err(http::HttpError::Cancelled);
                }
                let read = reader
                    .read(&mut buffer)
                    .map_err(|err| failure(Failure::Io(err), &self.cancel))?;
                if read == 0 {
                    return Ok(());
                }
                size += read;
                let chunk = buffer[..read].to_vec();
                if !self.events.send(Event::HttpBody((self.id, chunk))) {
                    return Err(http::HttpError::Cancelled);
                }
            }
        });
        self.active.lock().unwrap().remove(&self.id);
        self.line.write(
            &self.log,
            &self.signal,
            status,
            result.as_ref().err(),
            size,
            Some(started.elapsed()),
        );
        self.events.send(Event::HttpDone((self.id, result)));
    }
}

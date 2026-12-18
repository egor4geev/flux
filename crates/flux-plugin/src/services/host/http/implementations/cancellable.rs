use std::time::{Duration, Instant};

use ureq::unversioned::transport::time::Duration as Wait;
use ureq::unversioned::transport::{Buffers, NextTimeout, Transport};

use crate::services::host::http::{Cancellable, cancelled, cancelled_error};

/// A blocked read looks at the cancel flag this often.
const SLICE: Duration = Duration::from_millis(100);

impl<T: Transport> Transport for Cancellable<T> {
    fn buffers(&mut self) -> &mut dyn Buffers {
        self.inner.buffers()
    }

    fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), ureq::Error> {
        if cancelled() {
            return Err(cancelled_error());
        }
        self.inner.transmit_output(amount, timeout)
    }

    fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, ureq::Error> {
        let deadline = match timeout.after {
            Wait::NotHappening => None,
            after => Some(Instant::now() + *after),
        };
        loop {
            if cancelled() {
                return Err(cancelled_error());
            }
            let left = deadline.map(|deadline| deadline.saturating_duration_since(Instant::now()));
            let slice = left.map_or(SLICE, |left| left.min(SLICE));
            let result = self.inner.await_input(NextTimeout {
                after: Wait::Exact(slice.max(Duration::from_millis(1))),
                reason: timeout.reason,
            });
            match result {
                // A slice ran out, not the request's time.
                Err(ureq::Error::Timeout(_)) if left.is_none_or(|left| left > slice) => continue,
                result => return result,
            }
        }
    }

    fn is_open(&mut self) -> bool {
        self.inner.is_open()
    }

    fn is_tls(&self) -> bool {
        self.inner.is_tls()
    }
}

//! A receive with a timeout and a lock that survives poisoning.

use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use futures::channel::oneshot;

pub(crate) fn recv_with_timeout<T>(
    mut rx: oneshot::Receiver<T>,
    timeout: Duration,
) -> Option<Result<T, oneshot::Canceled>> {
    let deadline = Instant::now() + timeout;
    loop {
        match rx.try_recv() {
            Ok(Some(value)) => return Some(Ok(value)),
            Ok(None) => {
                if Instant::now() >= deadline {
                    return None;
                }
                thread::sleep(Duration::from_millis(15));
            }
            Err(_) => return Some(Err(oneshot::Canceled)),
        }
    }
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

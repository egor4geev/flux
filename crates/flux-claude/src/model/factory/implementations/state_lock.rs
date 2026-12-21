//! The shared state of a connection, locked even after a thread panicked with it.

use std::sync::Mutex;

pub(in crate::model::factory) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

//! A lock that survives poisoning.

use std::sync::Mutex;

pub(in crate::services::private) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

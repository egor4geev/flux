//! AVFoundation's player is main-thread-only: work goes to the main thread.

use std::cell::Cell;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_foundation::NSOperationQueue;

/// Runs `work` on the main thread: now if this is it, else through the main queue.
pub(in crate::services::video::macos) fn run_on_main(work: impl FnOnce() + Send + 'static) {
    if MainThreadMarker::new().is_some() {
        work();
        return;
    }
    let work = Cell::new(Some(work));
    let block = RcBlock::new(move || {
        if let Some(work) = work.take() {
            work();
        }
    });
    // SAFETY: the block owns what it runs.
    unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&block) };
}

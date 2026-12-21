use std::pin::Pin;
use std::sync::atomic::Ordering;
use std::task::{Context, Poll, ready};

use futures::{Stream, StreamExt};

use crate::api::TerminalEvent;
use crate::services::terminal::TerminalEvents;

impl Stream for TerminalEvents {
    type Item = TerminalEvent;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<TerminalEvent>> {
        let event = ready!(self.receiver.poll_next_unpin(cx));
        if event == Some(TerminalEvent::Wakeup) {
            self.wakeup_pending.store(false, Ordering::Release);
        }
        Poll::Ready(event)
    }
}

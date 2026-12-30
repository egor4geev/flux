use super::super::Pending;
use crate::membership::MembershipError;
use futures_channel::oneshot;
use gpui::{App, Global, Task};

impl Global for Pending {}

impl Pending {
    /// Runs `work` off the UI thread and `apply` on it, in call order.
    pub(super) fn run<T: Send + 'static>(
        cx: &mut App,
        work: impl FnOnce() -> Result<T, MembershipError> + Send + 'static,
        apply: impl FnOnce(&T, &mut App) + 'static,
    ) -> Task<Result<T, MembershipError>> {
        let app = cx.to_async();
        let background = cx.background_executor().clone();
        let (step, receive) = cx.default_global::<Self>().push(
            async move { background.spawn(async move { work() }).await },
            move |value| {
                let _ = app.update(|cx| apply(value, cx));
            },
        );
        cx.spawn(async move |_| step.await).detach();
        cx.spawn(async move |_| receive.await.unwrap_or(Err(MembershipError::Storage)))
    }

    /// Keep disk mutations and their notifications in call order. In particular,
    /// startup must not overwrite an activation, and a late reply cannot undo an
    /// unlink. Closing a view drops its receiver, never half of a disk/UI update.
    ///
    /// `work` starts only when the returned step is polled and its turn comes.
    pub(super) fn push<T, Work, Apply>(
        &mut self,
        work: Work,
        apply: Apply,
    ) -> (
        impl Future<Output = ()> + use<T, Work, Apply>,
        oneshot::Receiver<Result<T, MembershipError>>,
    )
    where
        Work: Future<Output = Result<T, MembershipError>>,
        Apply: FnOnce(&T),
    {
        let (finished, last) = oneshot::channel();
        let previous = self.0.replace(last);
        let (send, receive) = oneshot::channel();
        let step = async move {
            // Dropped at the end, whatever happens: a failed step must not block the next ones.
            let _finished: oneshot::Sender<()> = finished;
            if let Some(previous) = previous {
                let _ = previous.await;
            }
            let result = work.await;
            if let Ok(value) = &result {
                apply(value);
            }
            let _ = send.send(result);
        };
        (step, receive)
    }
}

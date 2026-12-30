/// The end of the queue: resolves once the last operation is over.
#[derive(Default)]
pub(in crate::services::membership) struct Pending(
    pub(in crate::services::membership) Option<futures_channel::oneshot::Receiver<()>>,
);

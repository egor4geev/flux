use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::channel::mpsc;
use futures::future::{FutureExt, OptionFuture};
use gpui::{AsyncWindowContext, Context};

use crate::workspace::Workspace;
use crate::workspace::run_tools::{Call, Watch, Watched};

/// A change nobody told of is noticed this much later at most.
const SAFETY: Duration = Duration::from_secs(1);

impl Call {
    /// Waits until `look` finds an answer: it is asked now, after every change of what is `watched`,
    /// and when `end` comes — then with `true`, for the last time.
    pub(in crate::workspace) async fn until<T>(
        &self,
        watched: Watched,
        end: Instant,
        cx: &mut AsyncWindowContext,
        mut look: impl FnMut(&mut Workspace, bool, &mut Context<Workspace>) -> Result<Option<T>, String>,
    ) -> Result<T, String> {
        // Before the first look: nothing happens unheard between it and the wait.
        let mut watch = self.update(cx, |workspace, _, cx| {
            Ok(Watch::new(watched, workspace, cx))
        })?;
        loop {
            let late = Instant::now() >= end;
            let found = self.update(cx, |workspace, _, cx| look(workspace, late, cx))?;
            if let Some(found) = found {
                return Ok(found);
            }
            if late {
                return Err("Nothing has changed in the time given. Try once more.".into());
            }
            let left = end.saturating_duration_since(Instant::now());
            let timer = cx.background_executor().timer(left.min(SAFETY));
            watch.next_change(timer).await;
        }
    }
}

impl Watch {
    fn new(watched: Watched, workspace: &Workspace, cx: &mut Context<Workspace>) -> Self {
        let (mut teller, changes) = mpsc::channel(0);
        // One that is waiting already hears of the next change as well.
        let mut tell = move || drop(teller.try_send(()));
        let subscription = match watched {
            Watched::Debugger => cx.observe(&workspace.debug.debugger, move |_, _, _| tell()),
            Watched::Runs | Watched::Output(_) => {
                cx.observe(&workspace.run.panel, move |_, _, _| tell())
            }
        };
        let printed = match watched {
            Watched::Output(serial) => {
                let panel = workspace.run.panel.read(cx);
                let run = panel.tabs().run(serial);
                run.map(|run| run.output.listen().fuse())
            }
            Watched::Runs | Watched::Debugger => None,
        };
        Self {
            changes: changes.fuse(),
            printed,
            _subscription: subscription,
        }
    }

    /// Until something changes, or `timer` is over.
    async fn next_change(&mut self, timer: impl Future<Output = ()>) {
        let printed: OptionFuture<_> = self
            .printed
            .as_mut()
            .map(|printed| printed.select_next_some())
            .into();
        let mut printed = std::pin::pin!(
            async move {
                // Without a program to listen to there is nothing to wake up for.
                if printed.await.is_none() {
                    std::future::pending::<()>().await;
                }
            }
            .fuse()
        );
        futures::select_biased! {
            () = self.changes.select_next_some() => {}
            () = printed => {}
            () = timer.fuse() => {}
        }
    }
}

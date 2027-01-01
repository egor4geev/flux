//! What telemetry counts of debugging: one event for a session that got as far as the program, and how
//! long it took. Neither names nor paths.

use std::time::{Duration, Instant};

use flux_dap::DebugStatus;
use gpui::Context;

use crate::base::telemetry::{self, DebugAdapterKind, EventValue, Metric};
use crate::debug::model::counting::adapter_kind;
use crate::debug::model::debugger::{Debugger, Session};

/// Longer ones are one kind: they are counted without waiting for the end.
const LONG: Duration = Duration::from_secs(120);

impl Session {
    /// Counts it once; nothing — the program has never run.
    pub(in crate::debug::model::debugger) fn count(&mut self) {
        let whose = match self.agent() {
            Some(_) => Metric::DebugLaunchAgent,
            None => Metric::DebugLaunchHuman,
        };
        if let Some((adapter, value)) = self.take_count() {
            telemetry::record_debug(whose, adapter, value);
        }
    }

    pub(super) fn take_count(&mut self) -> Option<(DebugAdapterKind, EventValue)> {
        let launched = self.launched?;
        if std::mem::replace(&mut self.counted, true) {
            return None;
        }
        self.counting = None;
        let kind = self.adapter.as_ref().map(adapter_kind);
        let value = took(launched.elapsed());
        Some((kind.unwrap_or(DebugAdapterKind::Custom), value))
    }
}

fn took(time: Duration) -> EventValue {
    match time.as_secs() {
        0 => EventValue::RunLt1s,
        1..=4 => EventValue::Run1To5s,
        5..=29 => EventValue::Run5To30s,
        30..=119 => EventValue::Run30sTo2m,
        _ => EventValue::RunGt2m,
    }
}

impl Debugger {
    /// The program of the session runs for the first time.
    pub(in crate::debug::model::debugger) fn note_launch(&mut self, cx: &mut Context<Self>) {
        let Some(session) = &mut self.session else {
            return;
        };
        let runs = matches!(session.status(), DebugStatus::Running | DebugStatus::Paused);
        if !runs || session.launched.is_some() {
            return;
        }
        session.launched = Some(Instant::now());
        telemetry::record_milestone(Metric::FirstRunOrDebug);
        let number = session.number;
        session.counting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LONG).await;
            this.update(cx, |this, _| {
                let session = this.session.as_mut();
                if let Some(session) = session.filter(|it| it.number == number) {
                    session.count();
                }
            })
            .ok();
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_goes_into_buckets() {
        let bucket = |seconds| took(Duration::from_secs(seconds));
        assert_eq!(bucket(0), EventValue::RunLt1s);
        assert_eq!(bucket(4), EventValue::Run1To5s);
        assert_eq!(bucket(29), EventValue::Run5To30s);
        assert_eq!(bucket(119), EventValue::Run30sTo2m);
        assert_eq!(bucket(120), EventValue::RunGt2m);
    }
}

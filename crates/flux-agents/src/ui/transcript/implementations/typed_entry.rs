use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_base::markdown::Block;

use crate::model::transcript::{TypedPoint, TypedText, type_on, typed_letters};
use crate::ui::transcript::TypedEntry;

/// A streaming answer whose text hasn't grown for this long is parsed and typed whole.
pub(in crate::ui::transcript) const SETTLE: Duration = Duration::from_millis(600);

impl TypedEntry {
    pub(in crate::ui::transcript) fn new(skip: bool, seen_len: usize, now: Instant) -> Self {
        Self {
            text: TypedText::default(),
            blocks: Rc::default(),
            shown: Vec::new(),
            shown_to: TypedPoint::default(),
            skip,
            streaming: true,
            seen_len,
            grown: now,
            settled: false,
            cut_short: false,
            last: true,
        }
    }

    /// Only a part of the answer is in sight, or more of it is actively arriving.
    pub(in crate::ui::transcript) fn is_active(&self) -> bool {
        !self.text.is_whole()
            && ((self.streaming && !self.settled) || self.text.is_behind(&self.blocks))
    }

    /// The answer is whole, and nothing follows it.
    pub(in crate::ui::transcript) fn can_type_again(&self) -> bool {
        self.last && !self.streaming && !self.is_active()
    }

    /// Tracks whether the raw text grew so quiet streaming answers can settle after [`SETTLE`].
    pub(in crate::ui::transcript) fn note_source(
        &mut self,
        len: usize,
        streaming: bool,
        now: Instant,
    ) {
        if len != self.seen_len {
            self.seen_len = len;
            self.grown = now;
            self.settled = false;
        }
        self.streaming = streaming;
        if !streaming {
            self.settled = false;
        }
    }

    /// How long until a quiet streaming answer settles; `None` when nothing waits to settle.
    pub(in crate::ui::transcript) fn settle_wait(&self, now: Instant) -> Option<Duration> {
        if !self.streaming || self.settled || self.text.is_whole() || self.text.is_paused() {
            return None;
        }
        Some(SETTLE.saturating_sub(now.saturating_duration_since(self.grown)))
    }

    /// Marks a quiet streaming answer settled once [`SETTLE`] has elapsed without growth.
    pub(in crate::ui::transcript) fn settle_if_quiet(&mut self, now: Instant) -> bool {
        if self.settle_wait(now).is_some_and(|wait| wait.is_zero()) {
            self.settled = true;
            return true;
        }
        false
    }

    /// The answer was parsed again.
    pub(in crate::ui::transcript) fn take(&mut self, blocks: &Rc<Vec<Block>>) {
        if Rc::ptr_eq(&self.blocks, blocks) && !self.skip {
            return;
        }
        let shown = typed_letters(&self.blocks, self.text.point());
        self.blocks = blocks.clone();
        self.text.settle_keeping(&self.blocks, shown);
        if std::mem::take(&mut self.skip) {
            self.text.catch_up(&self.blocks);
        }
        self.show(TypedPoint::default());
    }

    /// Types what is due; whether anything came into sight.
    pub(in crate::ui::transcript) fn advance(&mut self, speed: f32, now: Instant) -> bool {
        let typed = self.text.advance(&self.blocks, speed, now);
        if typed {
            self.show(self.shown_to);
        }
        typed
    }

    /// Everything received shows at once.
    pub(in crate::ui::transcript) fn catch_up(&mut self) {
        self.text.catch_up(&self.blocks);
        self.show(self.shown_to);
    }

    /// The answer is typed from its start again.
    pub(in crate::ui::transcript) fn type_again(&mut self) {
        self.text.type_again();
        self.show(TypedPoint::default());
    }

    /// Brings the blocks in sight up to the text's place; those before `from` are there already.
    fn show(&mut self, from: TypedPoint) {
        let to = self.text.point();
        type_on(&mut self.shown, &self.blocks, from, to);
        self.shown_to = to;
    }
}

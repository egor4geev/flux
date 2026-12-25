use std::rc::Rc;
use std::time::Instant;

use flux_base::markdown::Block;

use crate::model::transcript::{TypedPoint, TypedText, type_on};
use crate::ui::transcript::TypedEntry;

impl TypedEntry {
    pub(in crate::ui::transcript) fn new(skip: bool) -> Self {
        Self {
            text: TypedText::default(),
            blocks: Rc::default(),
            shown: Vec::new(),
            shown_to: TypedPoint::default(),
            skip,
            streaming: true,
            cut_short: false,
            last: true,
        }
    }

    /// Only a part of the answer is in sight, or more of it is on its way.
    pub(in crate::ui::transcript) fn is_active(&self) -> bool {
        !self.text.is_whole() && (self.streaming || self.text.is_behind(&self.blocks))
    }

    /// The answer is whole, and nothing follows it.
    pub(in crate::ui::transcript) fn can_type_again(&self) -> bool {
        self.last && !self.streaming && !self.is_active()
    }

    /// The answer was parsed again.
    pub(in crate::ui::transcript) fn take(&mut self, blocks: &Rc<Vec<Block>>) {
        if Rc::ptr_eq(&self.blocks, blocks) && !self.skip {
            return;
        }
        self.blocks = blocks.clone();
        self.text.settle(&self.blocks);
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

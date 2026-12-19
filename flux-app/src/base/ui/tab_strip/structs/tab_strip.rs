use std::cell::RefCell;
use std::rc::Rc;

use gpui::{AnyElement, ScrollHandle};

use crate::base::ui::tab_strip::State;

/// What a closed tab's ghost shows while it fades: its icon and labels as they were (built from
/// plain data — a ghost doesn't keep the tab's item alive). The strip sizes it to the tab's place.
pub type Face = Rc<dyn Fn() -> AnyElement>;

/// The motion of one tab strip, kept from frame to frame by the strip's owner; clones share it.
/// The strip is a scrolling row tracked by `scroll`, one element per tab ([`TabStrip::tab`]), the
/// ghosts after the tabs ([`TabStrip::ghosts`]), the highlight behind them
/// ([`TabStrip::highlight`]).
#[derive(Clone)]
pub struct TabStrip {
    pub(in crate::base::ui::tab_strip) state: Rc<RefCell<State>>,
    pub(in crate::base::ui::tab_strip) scroll: ScrollHandle,
}

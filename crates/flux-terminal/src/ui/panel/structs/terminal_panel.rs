use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{FocusHandle, ScrollHandle};

use crate::model::start_failure::StartFailure;
use crate::ui::panel::{Menu, PanelTab};
use flux_base::components as ui;
use flux_base::tab_strip::TabStrip;

/// The window's terminal panel.
pub struct TerminalPanel {
    pub(in crate::ui::panel) tabs: Vec<PanelTab>,
    pub(in crate::ui::panel) active: usize,
    /// New terminals start here (the project root).
    pub(in crate::ui::panel) root: Option<PathBuf>,
    /// Shared with the Git window: they take turns in the island under the editor.
    pub(in crate::ui::panel) height: ui::BottomIslandHeight,
    /// The top edge is being dragged: the handle's line stays lit.
    pub(in crate::ui::panel) resizing: bool,
    /// Focus of the empty panel.
    pub(in crate::ui::panel) focus_handle: FocusHandle,
    /// Why the last terminal couldn't start, and the folder it was to start in: a card stands in its place until it
    /// starts, or a tab is chosen.
    pub(in crate::ui::panel) failure: Option<(StartFailure, Option<PathBuf>)>,
    pub(in crate::ui::panel) tab_scroll: ScrollHandle,
    /// How wide the header was drawn last: it says what the header has room for ([`crate::model::fit`]).
    pub(in crate::ui::panel) header_width: Rc<Cell<f32>>,
    /// The strip's motion (`flux_base::tab_strip`): the highlight gliding to the active tab, tabs
    /// gliding into place, closed ones fading out.
    pub(in crate::ui::panel) tab_strip: TabStrip,
    /// Where a dragged terminal tab would land in the strip: the index it would get.
    pub(in crate::ui::panel) drop_index: Option<usize>,
    pub(in crate::ui::panel) menu: Option<Menu>,
}

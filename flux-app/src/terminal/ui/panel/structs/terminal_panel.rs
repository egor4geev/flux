use std::path::PathBuf;

use gpui::{FocusHandle, ScrollHandle, SharedString};

use crate::base::components as ui;
use crate::base::tab_strip::TabStrip;
use crate::terminal::ui::panel::{Menu, PanelTab};

/// The window's terminal panel.
pub struct TerminalPanel {
    pub(in crate::terminal::ui::panel) tabs: Vec<PanelTab>,
    pub(in crate::terminal::ui::panel) active: usize,
    /// New terminals start here (the project root).
    pub(in crate::terminal::ui::panel) root: Option<PathBuf>,
    /// Shared with the Git window: they take turns in the island under the editor.
    pub(in crate::terminal::ui::panel) height: ui::BottomIslandHeight,
    /// The top edge is being dragged: the handle's line stays lit.
    pub(in crate::terminal::ui::panel) resizing: bool,
    /// Focus of the empty panel.
    pub(in crate::terminal::ui::panel) focus_handle: FocusHandle,
    /// Why the last terminal couldn't start.
    pub(in crate::terminal::ui::panel) error: Option<SharedString>,
    pub(in crate::terminal::ui::panel) tab_scroll: ScrollHandle,
    /// The strip's motion (`crate::base::tab_strip`): the highlight gliding to the active tab, tabs
    /// gliding into place, closed ones fading out.
    pub(in crate::terminal::ui::panel) tab_strip: TabStrip,
    /// Where a dragged terminal tab would land in the strip: the index it would get.
    pub(in crate::terminal::ui::panel) drop_index: Option<usize>,
    pub(in crate::terminal::ui::panel) menu: Option<Menu>,
}

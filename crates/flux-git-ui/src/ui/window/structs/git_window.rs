use gpui::{Entity, FocusHandle, ScrollHandle};

use crate::GitStore;
use crate::ui::window::{Menu, WindowTab};
use flux_base::components as ui;
use flux_base::tab_strip::TabStrip;

pub struct GitWindow {
    pub(in crate::ui::window) git: Entity<GitStore>,
    pub(in crate::ui::window) tabs: Vec<WindowTab>,
    pub(in crate::ui::window) active: usize,
    pub(in crate::ui::window) height: ui::BottomIslandHeight,
    pub(in crate::ui::window) resizing: bool,
    pub(in crate::ui::window) focus_handle: FocusHandle,
    pub(in crate::ui::window) tab_scroll: ScrollHandle,
    /// The strip's motion (`flux_base::tab_strip`): the highlight gliding to the active tab, tabs
    /// gliding into place, closed ones fading out.
    pub(in crate::ui::window) tab_strip: TabStrip,
    pub(in crate::ui::window) drop_index: Option<usize>,
    pub(in crate::ui::window) menu: Option<Menu>,
    /// Shown in the big window, not in the island.
    pub(in crate::ui::window) big: bool,
}

use gpui::{Entity, FocusHandle, ScrollHandle};

use crate::base::components as ui;
use crate::base::tab_strip::TabStrip;
use crate::git::GitStore;
use crate::git::ui::window::{Menu, WindowTab};

pub struct GitWindow {
    pub(in crate::git::ui::window) git: Entity<GitStore>,
    pub(in crate::git::ui::window) tabs: Vec<WindowTab>,
    pub(in crate::git::ui::window) active: usize,
    pub(in crate::git::ui::window) height: ui::BottomIslandHeight,
    pub(in crate::git::ui::window) resizing: bool,
    pub(in crate::git::ui::window) focus_handle: FocusHandle,
    pub(in crate::git::ui::window) tab_scroll: ScrollHandle,
    /// The strip's motion (`crate::base::tab_strip`): the highlight gliding to the active tab, tabs
    /// gliding into place, closed ones fading out.
    pub(in crate::git::ui::window) tab_strip: TabStrip,
    pub(in crate::git::ui::window) drop_index: Option<usize>,
    pub(in crate::git::ui::window) menu: Option<Menu>,
}

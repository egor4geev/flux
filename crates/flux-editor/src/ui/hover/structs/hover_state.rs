use std::ops::Range;
use std::rc::Rc;

use gpui::Task;

use crate::ui::hover::{Content, Pending, Popup, Shown};
use flux_base::links;

/// Hover state of an editor (`Editor::hover`).
#[derive(Default)]
pub struct HoverState {
    /// The mouse rests over a symbol: the popup shows when the timer fires.
    pub(in crate::ui::hover) pending: Option<Pending>,
    pub(in crate::ui::hover) popup: Option<Popup>,
    /// The character under the mouse, as of its last move over the text.
    pub(in crate::ui::hover) mouse_over: Option<usize>,
    /// The mouse is over the popup.
    pub(in crate::ui::hover) over_popup: bool,
    /// The mouse left the symbol: the popup hides after [`HIDE_DELAY`].
    ///
    /// [`HIDE_DELAY`]: crate::ui::hover::implementations::hiding::HIDE_DELAY
    pub(in crate::ui::hover) hide_task: Option<Task<()>>,
    pub(in crate::ui::hover) next_id: usize,
    /// ⌘ is held over this word: it is drawn as a link.
    pub(in crate::ui::hover) link: Option<Range<usize>>,
    /// The plugin's link `link` is (part 10.3).
    pub(in crate::ui::hover) plugin_link: Option<links::Link>,
    /// What the popup drawn last showed, while it shows the same.
    pub(in crate::ui::hover) content: Option<Rc<Content>>,
    /// The popup closing, and moving to another place (F2 / ⇧F2).
    pub(in crate::ui::hover) motion: crate::git_gutter::PopupMotion<Shown>,
}

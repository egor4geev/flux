use std::ops::Range;
use std::rc::Rc;

use gpui::Task;

use crate::base::links;
use crate::editor::ui::hover::{Content, Pending, Popup, Shown};

/// Hover state of an editor (`Editor::hover`).
#[derive(Default)]
pub struct HoverState {
    /// The mouse rests over a symbol: the popup shows when the timer fires.
    pub(in crate::editor::ui::hover) pending: Option<Pending>,
    pub(in crate::editor::ui::hover) popup: Option<Popup>,
    /// The character under the mouse, as of its last move over the text.
    pub(in crate::editor::ui::hover) mouse_over: Option<usize>,
    /// The mouse is over the popup.
    pub(in crate::editor::ui::hover) over_popup: bool,
    /// The mouse left the symbol: the popup hides after [`HIDE_DELAY`].
    ///
    /// [`HIDE_DELAY`]: crate::editor::ui::hover::implementations::hiding::HIDE_DELAY
    pub(in crate::editor::ui::hover) hide_task: Option<Task<()>>,
    pub(in crate::editor::ui::hover) next_id: usize,
    /// ⌘ is held over this word: it is drawn as a link.
    pub(in crate::editor::ui::hover) link: Option<Range<usize>>,
    /// The plugin's link `link` is (part 10.3).
    pub(in crate::editor::ui::hover) plugin_link: Option<links::Link>,
    /// What the popup drawn last showed, while it shows the same.
    pub(in crate::editor::ui::hover) content: Option<Rc<Content>>,
    /// The popup closing, and moving to another place (F2 / ⇧F2).
    pub(in crate::editor::ui::hover) motion: crate::editor::git_gutter::PopupMotion<Shown>,
}

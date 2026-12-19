use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use gpui::{ListState, Task};

use crate::base::settings::MarkdownLayout;
use crate::editor::model::markdown_preview::Doc;
use crate::editor::ui::markdown_preview::ListGlide;

// --- The state in the editor ---

/// A Markdown file's preview in its editor.
pub struct MarkdownState {
    pub layout: MarkdownLayout,
    pub(in crate::editor::ui::markdown_preview) doc: Rc<Doc>,
    pub(in crate::editor::ui::markdown_preview) list: ListState,
    /// The preview's width in the last frame: the column for the pictures.
    pub(in crate::editor::ui::markdown_preview) width: Rc<Cell<f32>>,
    /// The editor's top line the preview last followed.
    pub(in crate::editor::ui::markdown_preview) synced: Rc<Cell<Option<f32>>>,
    /// The parse after an edit (dropping it cancels it).
    pub(in crate::editor::ui::markdown_preview) parse: Option<Task<()>>,
    /// The text changed while the preview was hidden (Editor Only): it parses when shown.
    pub(in crate::editor::ui::markdown_preview) stale: bool,
    /// A jump of the preview on its way.
    pub(in crate::editor::ui::markdown_preview) glide: Option<ListGlide>,
    /// When the layout last changed, and from which: the pane that came fades in.
    pub(in crate::editor::ui::markdown_preview) switched: Option<(Instant, MarkdownLayout)>,
    /// When each local picture was first drawn loaded (or failed): it fades in once, not each
    /// time the list draws its row again.
    pub(in crate::editor::ui::markdown_preview) pictures: Rc<RefCell<HashMap<PathBuf, Instant>>>,
}

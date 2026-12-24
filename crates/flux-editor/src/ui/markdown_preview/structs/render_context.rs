use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use gpui::{ListState, WeakEntity};

use crate::Editor;
use crate::model::markdown_preview::Doc;
use crate::ui::markdown_preview::MeasuredTables;

/// What the preview's items need to draw themselves.
pub(in crate::ui::markdown_preview) struct Ctx {
    pub(in crate::ui::markdown_preview) doc: Rc<Doc>,
    pub(in crate::ui::markdown_preview) dir: Option<PathBuf>,
    pub(in crate::ui::markdown_preview) width: Rc<Cell<f32>>,
    pub(in crate::ui::markdown_preview) list: ListState,
    pub(in crate::ui::markdown_preview) anchors: HashMap<String, usize>,
    pub(in crate::ui::markdown_preview) editor: WeakEntity<Editor>,
    pub(in crate::ui::markdown_preview) pictures: Rc<RefCell<HashMap<PathBuf, Instant>>>,
    pub(in crate::ui::markdown_preview) tables: MeasuredTables,
}

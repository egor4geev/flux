use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{Entity, EntityId, FocusHandle, Subscription, UniformListScrollHandle, WeakEntity};

use crate::Editor;
use crate::lsp::LspStore;
use crate::model::problems::{ProblemFiles, ProblemRow, ProblemScope};
use crate::ui::problems::{PanelMenu, SeenDocument};
use flux_base::components as ui;

/// The Problems panel: what the window knows of the project's problems, and the list of them.
pub struct ProblemsPanel {
    pub(in crate::ui::problems) files: ProblemFiles,
    pub(in crate::ui::problems) scope: ProblemScope,
    /// The list as it is drawn, made again when the problems, the scope or the active file change.
    pub(in crate::ui::problems) rows: Vec<ProblemRow>,
    /// The problem chosen in the list: its file and its place among the file's.
    pub(in crate::ui::problems) selected: Option<(Arc<Path>, usize)>,
    pub(in crate::ui::problems) root: Option<PathBuf>,
    pub(in crate::ui::problems) lsp: Entity<LspStore>,
    /// The document of the active tab, and its file.
    pub(in crate::ui::problems) editor: Option<WeakEntity<Editor>>,
    pub(in crate::ui::problems) active: Option<Arc<Path>>,
    pub(in crate::ui::problems) seen: HashMap<EntityId, SeenDocument>,
    pub(in crate::ui::problems) height: ui::BottomIslandHeight,
    pub(in crate::ui::problems) resizing: bool,
    pub(in crate::ui::problems) segments: Rc<ui::Segments>,
    pub(in crate::ui::problems) scroll: UniformListScrollHandle,
    pub(in crate::ui::problems) focus_handle: FocusHandle,
    pub(in crate::ui::problems) menu: Option<PanelMenu>,
    pub(in crate::ui::problems) _servers: Subscription,
}

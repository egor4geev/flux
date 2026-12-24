use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{Bounds, Entity, FocusHandle, Pixels, ScrollHandle, SharedString, Subscription, Task};

use crate::agents::AgentStore;
use crate::base::input::TextInput;
use crate::base::prompt_input::PromptInput;
use crate::project::model::new_project::IdentifierKind;
use crate::project::services::new_project::Destination;
use crate::project::ui::new_project::{Phase, Stop};

/// The form over the window.
pub(crate) struct NewProjectForm {
    /// The window's agents: who gets the first task.
    pub(in crate::project::ui::new_project) store: Entity<AgentStore>,
    pub(in crate::project::ui::new_project) name: Entity<TextInput>,
    pub(in crate::project::ui::new_project) identifier: Entity<TextInput>,
    pub(in crate::project::ui::new_project) task: Entity<PromptInput>,
    /// The folder the project's own will be in.
    pub(in crate::project::ui::new_project) parent: PathBuf,
    /// The index of the chosen preset.
    pub(in crate::project::ui::new_project) preset: usize,
    /// The identifiers the user wrote, by whose rules they follow: another preset doesn't take one
    /// away. The others are made of the name.
    pub(in crate::project::ui::new_project) identifiers: HashMap<IdentifierKind, String>,
    pub(in crate::project::ui::new_project) editing_identifier: bool,
    /// What stands at the project's place; `None` while it isn't known.
    pub(in crate::project::ui::new_project) destination: Option<Destination>,
    pub(in crate::project::ui::new_project) checking: Option<Task<()>>,
    /// "Create" was pressed: an empty name is an error from now on.
    pub(in crate::project::ui::new_project) tried: bool,
    /// Why the last try failed, when no field is to blame.
    pub(in crate::project::ui::new_project) failure: Option<SharedString>,
    /// Why the first task can't go.
    pub(in crate::project::ui::new_project) task_error: Option<SharedString>,
    /// The system's folder dialog is open.
    pub(in crate::project::ui::new_project) picking: bool,
    pub(in crate::project::ui::new_project) phase: Phase,
    /// The keyboard outside the fields.
    pub(in crate::project::ui::new_project) focus: FocusHandle,
    pub(in crate::project::ui::new_project) stop: Stop,
    /// The highlighted row of the open list of presets.
    pub(in crate::project::ui::new_project) menu: Option<usize>,
    pub(in crate::project::ui::new_project) menu_scroll: ScrollHandle,
    /// Where the preset's field was drawn: the list opens at it.
    pub(in crate::project::ui::new_project) preset_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(in crate::project::ui::new_project) _subscriptions: Vec<Subscription>,
}

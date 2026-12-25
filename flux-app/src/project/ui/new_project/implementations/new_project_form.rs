use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, ScrollHandle,
    Window,
};

use crate::agents::AgentStore;
use crate::base::agent_registry;
use crate::base::input::{InputEvent, TextInput};
use crate::base::prompt_input::{PromptInput, PromptInputEvent};
use crate::i18n::tr;
use crate::project::model::new_project::{IdentifierKind, NameError, Preset, check_name, presets};
use crate::project::recent;
use crate::project::services::new_project::{Destination, inspect};
use crate::project::ui::new_project::{CreatedProject, NewProjectForm, Phase, Stop};

/// The task's field grows up to this many rows.
const TASK_ROWS: usize = 6;

impl EventEmitter<DismissEvent> for NewProjectForm {}
/// The project is written, or asked to be opened again.
impl EventEmitter<CreatedProject> for NewProjectForm {}

impl Focusable for NewProjectForm {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl NewProjectForm {
    pub(crate) fn new(
        store: Entity<AgentStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| TextInput::new(tr("For example, atlas"), cx).borderless());
        let identifier = cx.new(|cx| TextInput::new("", cx).code().compact());
        let task = cx.new(|cx| {
            PromptInput::new(tr("For example, add a profile page"), cx).max_rows(TASK_ROWS)
        });
        let subscriptions = vec![
            cx.subscribe(&name, |this, _, InputEvent::Changed, cx| {
                this.failure = None;
                this.look_at_place(cx);
            }),
            cx.subscribe(&identifier, |this, field, InputEvent::Changed, cx| {
                let text = field.read(cx).text().trim().to_string();
                if let Some(kind) = this.preset().identifier.filter(|_| this.editing_identifier) {
                    this.identifiers.insert(kind, text);
                    cx.notify();
                }
            }),
            cx.subscribe(&task, |this, _, event, cx| {
                if matches!(event, PromptInputEvent::Changed) {
                    this.task_error = None;
                    cx.notify();
                }
            }),
            cx.observe(&store, |_, _, cx| cx.notify()),
        ];
        // The window gives the keyboard to the form as a whole; it goes on to the name.
        cx.defer_in(window, |this, window, cx| {
            this.go_to(Stop::Name, window, cx)
        });
        let mut form = Self {
            store,
            name,
            identifier,
            task,
            parent: usual_parent(),
            preset: 0,
            identifiers: HashMap::new(),
            editing_identifier: false,
            destination: None,
            checking: None,
            tried: false,
            failure: None,
            task_error: None,
            picking: false,
            phase: Phase::default(),
            focus: cx.focus_handle(),
            stop: Stop::Name,
            menu: None,
            menu_scroll: ScrollHandle::new(),
            preset_bounds: Rc::new(Cell::new(Bounds::default())),
            _subscriptions: subscriptions,
        };
        form.look_at_place(cx);
        form
    }

    /// The project is being written: the form can't go now.
    pub(crate) fn is_writing(&self) -> bool {
        self.phase == Phase::Writing
    }

    pub(in crate::project::ui::new_project) fn preset(&self) -> &'static Preset {
        &presets()[self.preset]
    }

    /// The name as the folder will have it.
    pub(in crate::project::ui::new_project) fn project_name(&self, cx: &App) -> String {
        self.name.read(cx).text().trim().to_string()
    }

    /// What is wrong with the name, once there is one or "Create" was pressed.
    pub(in crate::project::ui::new_project) fn name_error(&self, cx: &App) -> Option<NameError> {
        check_name(&self.project_name(cx))
            .err()
            .filter(|error| *error != NameError::Empty || self.tried)
    }

    /// The identifier of the preset's manifest: the user's, or one made of the name.
    pub(in crate::project::ui::new_project) fn identifier(
        &self,
        name: &str,
    ) -> Option<(IdentifierKind, String)> {
        let kind = self.preset().identifier?;
        let id = self.identifiers.get(&kind).filter(|id| !id.is_empty());
        Some((kind, id.cloned().unwrap_or_else(|| kind.suggest(name))))
    }

    /// The identifier is worth a line: it isn't the name itself.
    pub(in crate::project::ui::new_project) fn shows_identifier(&self, cx: &App) -> bool {
        let name = self.project_name(cx);
        if self.editing_identifier {
            return self.preset().identifier.is_some();
        }
        !name.is_empty() && self.identifier(&name).is_some_and(|(_, id)| id != name)
    }

    /// Looks at what stands where the project will be, off the window's thread: the folder may be on
    /// a slow volume.
    pub(in crate::project::ui::new_project) fn look_at_place(&mut self, cx: &mut Context<Self>) {
        self.destination = None;
        let name = self.project_name(cx);
        let named = check_name(&name).is_ok();
        let parent = self.parent.clone();
        let look = cx.background_spawn(async move {
            match named {
                true => Some(inspect(&parent, &name)),
                // Without a name, only the folder itself may be wrong.
                false => Some(inspect(&parent, ""))
                    .filter(|found| matches!(found, Destination::NoParent | Destination::Denied)),
            }
        });
        // A newer look takes the place of this one, and its answer with it.
        self.checking = Some(cx.spawn(async move |this, cx| {
            let found = look.await;
            this.update(cx, |this, cx| {
                this.destination = found;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// The agent the first task goes to: the default one, else any that is ready. One still being
    /// looked for will do: the new project's window waits for it.
    pub(in crate::project::ui::new_project) fn task_agent(&self, cx: &App) -> Option<String> {
        let store = self.store.read(cx);
        let default = agent_registry::default_enabled_factory(cx)
            .map(|agent| agent.descriptor().id.as_str().to_string());
        let ready = |id: &String| store.is_agent_ready(id);
        default
            .clone()
            .filter(ready)
            .or_else(|| {
                agent_registry::enabled_factories(cx)
                    .iter()
                    .map(|agent| agent.descriptor().id.as_str().to_string())
                    .find(ready)
            })
            .or(default.filter(|id| store.is_agent_checking(id)))
    }

    pub(in crate::project::ui::new_project) fn choose_preset(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        self.preset = index;
        self.editing_identifier = false;
        self.failure = None;
        cx.notify();
    }

    /// The identifier becomes a field, with the text to change selected.
    pub(in crate::project::ui::new_project) fn edit_identifier(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((_, id)) = self.identifier(&self.project_name(cx)) else {
            return;
        };
        // The field tells of the change once the form is told that it is being edited.
        self.editing_identifier = true;
        self.identifier.update(cx, |field, cx| {
            field.set_text(&id, cx);
            field.select_all(cx);
        });
        self.go_to(Stop::Identifier, window, cx);
    }

    /// "Done": the field goes, unless what is in it can't be used.
    pub(in crate::project::ui::new_project) fn finish_identifier(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = self.project_name(cx);
        let usable = self
            .identifier(&name)
            .is_none_or(|(kind, id)| kind.accepts(&id));
        if usable {
            self.editing_identifier = false;
            self.go_to(Stop::Location, window, cx);
        }
    }
}

/// Where the last project was made or opened from, else the home folder.
fn usual_parent() -> PathBuf {
    recent::load()
        .first()
        .and_then(|root| root.parent().map(PathBuf::from))
        .or_else(flux_platform::paths::home)
        .unwrap_or_else(|| PathBuf::from(std::path::MAIN_SEPARATOR_STR))
}

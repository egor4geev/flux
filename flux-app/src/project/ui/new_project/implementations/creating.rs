//! From the button to the files on the disk: the folder's dialog, the checks, the write and its failures.

use std::path::PathBuf;

use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{Context, PathPromptOptions, Window};

use crate::base::dialog::{self, Dialog};
use crate::i18n::{tr, trf};
use crate::project::model::new_project::{check_name, plan};
use crate::project::services::new_project::{Destination, Unfinished, WriteError, undo, write};
use crate::project::ui::new_project::implementations::messages;
use crate::project::ui::new_project::{CreatedProject, FirstTask, NewProjectForm, Phase, Stop};

impl NewProjectForm {
    /// "Browse…": one folder from the system's dialog. Closed without one, it changes nothing.
    pub(in crate::project::ui::new_project) fn pick_parent(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.picking || self.phase != Phase::Editing {
            return;
        }
        self.picking = true;
        self.stop = Stop::Location;
        window.focus(&self.focus);
        cx.notify();
        #[cfg(feature = "scenario")]
        if let Some(folder) = std::env::var_os("FLUX_SCENARIO_FOLDER") {
            // The system's dialog can't be driven: the scenario names what was chosen in it (an
            // empty path — "Cancel").
            let folder = PathBuf::from(folder);
            return self.picked(Some(folder).filter(|path| !path.as_os_str().is_empty()), cx);
        }
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let answer = paths.await;
            // The form may be gone by now: then nobody waits for the answer.
            this.update(cx, |this, cx| match answer {
                Ok(Err(error)) => {
                    log::warn!("the folder dialog: {error}");
                    this.failure = Some(tr("The folder dialog didn’t open").into());
                    this.picked(None, cx);
                }
                Ok(Ok(paths)) => this.picked(paths.and_then(|paths| paths.into_iter().next()), cx),
                Err(_) => this.picked(None, cx),
            })
            .ok();
        })
        .detach();
    }

    fn picked(&mut self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        self.picking = false;
        if let Some(folder) = folder {
            self.parent = folder;
            self.failure = None;
            self.look_at_place(cx);
        }
        cx.notify();
    }

    /// "Create Project": writes the files, once. What is wrong with a field is said at it, and the
    /// keyboard goes there.
    pub(in crate::project::ui::new_project) fn create(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match &self.phase {
            Phase::Writing => return,
            Phase::Created(project) => return cx.emit(project.clone()),
            Phase::Editing => {}
        }
        self.tried = true;
        self.failure = None;
        cx.notify();
        let name = self.project_name(cx);
        if check_name(&name).is_err() {
            return self.go_to(Stop::Name, window, cx);
        }
        let identifier = self.identifier(&name);
        if identifier
            .as_ref()
            .is_some_and(|(kind, id)| !kind.accepts(id))
        {
            return self.edit_identifier(window, cx);
        }
        if let Some(stop) = self.destination.and_then(blamed) {
            return self.go_to(stop, window, cx);
        }
        let Ok(task) = self.first_task(cx) else {
            self.task_error = Some(
                tr("No agent is ready to take the task. Connect one in Settings → Agents, or clear the field.")
                    .into(),
            );
            return self.go_to(Stop::Task, window, cx);
        };
        let identifier = identifier.map(|(_, id)| id).unwrap_or_default();
        let files = match plan(self.preset(), &name, &identifier) {
            Ok(files) => files,
            Err(error) => {
                log::error!("the preset {}: {error:?}", self.preset().id);
                self.failure = Some(tr("This preset is broken. Choose another one.").into());
                return;
            }
        };
        self.phase = Phase::Writing;
        let parent = self.parent.clone();
        let written = cx.background_spawn(async move { write(&parent, &name, &files) });
        cx.spawn_in(window, async move |this, cx| {
            let written = written.await;
            this.update_in(cx, |this, window, cx| match written {
                Ok(root) => this.created(root, task, window, cx),
                Err(error) => this.not_written(error, window, cx),
            })
            .ok();
        })
        .detach();
    }

    /// The task in the field with the agent it goes to; `Err` — there is a task and nobody to take it.
    fn first_task(&self, cx: &Context<Self>) -> Result<Option<FirstTask>, ()> {
        let text = self.task.read(cx).text();
        if text.trim().is_empty() {
            return Ok(None);
        }
        let agent = self.task_agent(cx).ok_or(())?;
        Ok(Some(FirstTask { agent, text }))
    }

    fn created(
        &mut self,
        root: PathBuf,
        task: Option<FirstTask>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let preset = self.preset();
        let project = CreatedProject {
            entry: preset.entry.as_ref().map(|entry| root.join(entry)),
            next: messages::next_steps(preset),
            task,
            root,
        };
        self.phase = Phase::Created(project.clone());
        // The fields go: the keyboard can't stay in one of them.
        self.go_to(Stop::Create, window, cx);
        cx.emit(project);
    }

    fn not_written(&mut self, error: WriteError, window: &mut Window, cx: &mut Context<Self>) {
        self.phase = Phase::Editing;
        cx.notify();
        match error {
            WriteError::Refused(destination) => {
                self.destination = Some(destination);
                let stop = blamed(destination).unwrap_or(Stop::Name);
                self.go_to(stop, window, cx);
            }
            WriteError::Folder(error) => {
                let reason = messages::about_disk(&error);
                self.failure = Some(trf("The project wasn’t created: {0}.", &[&reason]).into());
            }
            WriteError::Unfinished(unfinished) => self.ask_about_rest(unfinished, window, cx),
        }
    }

    /// The write stopped halfway: what was made stays or goes, as the user says.
    fn ask_about_rest(
        &mut self,
        unfinished: Unfinished,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The place has changed: the half of the project is there.
        self.look_at_place(cx);
        let answer = dialog::ask(
            Dialog::warning(tr("The project isn’t complete"))
                .message(trf(
                    "Writing stopped at {0}: {1}. What was created is in {2}.",
                    &[
                        &unfinished.stopped_at,
                        &messages::about_disk(&unfinished.error),
                        &tilde(&unfinished.root),
                    ],
                ))
                .normal(tr("Keep as Is"))
                .primary(tr("Delete What Was Created")),
            window,
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let delete = answer.await.is_some_and(|answer| answer.button == 1);
            if !delete {
                return;
            }
            let left = cx
                .background_executor()
                .spawn(async move { undo(&unfinished) })
                .await;
            this.update(cx, |this, cx| {
                if let Some(left) = left.last() {
                    // The outermost of what stayed: the rest is in it.
                    this.failure = Some(
                        trf(
                            "Not everything was deleted: {0} has changed since. Look at it yourself.",
                            &[&tilde(left)],
                        )
                        .into(),
                    );
                }
                this.look_at_place(cx);
            })
            .ok();
        })
        .detach();
    }
}

/// The field at fault for the place.
fn blamed(destination: Destination) -> Option<Stop> {
    match destination {
        Destination::Free | Destination::Empty => None,
        Destination::Occupied | Destination::NotAFolder => Some(Stop::Name),
        Destination::NoParent | Destination::Denied => Some(Stop::Location),
    }
}

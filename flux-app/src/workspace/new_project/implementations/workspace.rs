//! The window's part: the form, the opened project, its first task.

use flux_core::Document;
use gpui::{BorrowAppContext, Context, Entity, SharedString, Window};

use crate::agents::session::SessionDraft;
use crate::base::notifications::Notification;
use crate::base::{agent_registry, region_guard};
use crate::frame::start_screen::{AgentTask, display_name};
use crate::i18n::{tr, trf};
use crate::project::new_project::{CreatedProject, FirstTask, NewProjectForm};
use crate::workspace::Workspace;
use crate::workspace::new_project::{Opening, Waiting, stop_waiting, waiting_root};
use crate::workspace::windows::project_window;

impl Workspace {
    /// The form over the window; while it is open, the command closes it — unless it is writing.
    pub(in crate::workspace) fn new_project(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = self.modal_view::<NewProjectForm>();
        if open.is_some_and(|form| form.read(cx).is_writing()) {
            return;
        }
        let store = self.claude.clone();
        self.toggle_dialog(window, cx, |window, cx| {
            NewProjectForm::new(store, window, cx)
        });
        if let Some(form) = self.modal_view::<NewProjectForm>() {
            cx.subscribe_in(&form, window, |this, form, project, window, cx| {
                this.open_created(form, project, window, cx)
            })
            .detach();
            // Put away, it takes the wait for its project with it.
            cx.subscribe(&form, |_, form, _: &gpui::DismissEvent, cx| {
                stop_waiting(&form, cx)
            })
            .detach();
        }
    }

    /// The files are on the disk: the project opens with its first file.
    fn open_created(
        &mut self,
        form: &Entity<NewProjectForm>,
        project: &CreatedProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let windows = cx.observe_new::<Workspace>(|_, window, cx| {
            let Some(window) = window else { return };
            // The window is only being made.
            cx.defer_in(window, |this, window, cx| this.take_created(window, cx));
        });
        cx.default_global::<Opening>().0 = Some(Waiting {
            project: project.clone(),
            form: form.downgrade(),
            _windows: windows,
        });
        let files = project.entry.iter().cloned().collect();
        self.open_project(project.root.clone(), files, window, cx);
        self.take_created(window, cx);
        // The folder was there, empty, and open in another window: that one came forward.
        if let Some(other) = waiting_root(cx).and_then(|root| project_window(&root, cx)) {
            other
                .update(cx, |this, window, cx| this.take_created(window, cx))
                .ok();
        }
    }

    /// This window has the project that waits: the form goes, the user hears what to do next, the
    /// task goes to its agent.
    fn take_created(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ours = |waiting: &mut Waiting| {
            self.root.as_deref().is_some_and(|open| {
                let root = &waiting.project.root;
                let root = flux_platform::path_style::canonicalize(root);
                root.is_ok_and(|root| flux_platform::same_path(open, &root))
            })
        };
        let taken = cx.update_default_global(|opening: &mut Opening, _| opening.0.take_if(ours));
        let Some(Waiting { project, form, .. }) = taken else {
            return;
        };
        form.update(cx, |_, cx| cx.emit(gpui::DismissEvent)).ok();
        let created = trf("Project “{0}” is created", &[&display_name(&project.root)]);
        let mut told = Notification::success(created);
        if let Some(next) = &project.next {
            told = told.body(trf(
                "Next: {0}. Flux installs and runs nothing by itself.",
                &[next],
            ));
        }
        self.notify(told, cx);
        if let Some(task) = project.task {
            self.when_agent_known(task.agent.clone(), window, cx, |this, window, cx| {
                this.send_first_task(task, window, cx)
            });
        }
    }

    fn send_first_task(&mut self, task: FirstTask, window: &mut Window, cx: &mut Context<Self>) {
        let name = agent_registry::display_name(&task.agent, cx);
        let sent = match region_guard::verdict_for(&task.agent, cx).refusal() {
            Some(refusal) => Err(refusal.message_for(&name).into()),
            None => {
                let task = AgentTask {
                    text: task.text.clone(),
                    project: self.root.clone(),
                    agent: task.agent.clone(),
                    mode: None,
                };
                self.start_task(task, cx)
            }
        };
        if let Err(reason) = sent {
            self.keep_first_task(task, reason, window, cx);
        }
    }

    /// The task stays in the field of a new chat; with no agent to have a chat with, in a new
    /// document.
    fn keep_first_task(
        &mut self,
        task: FirstTask,
        reason: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chat = self.claude.update(cx, |store, cx| {
            store.new_session_for(Some(&task.agent), None, cx)
        });
        let place = match chat {
            Some(chat) => {
                chat.update(cx, |chat, _| {
                    chat.set_draft(SessionDraft {
                        prompt: Some(task.text),
                        attachments: Vec::new(),
                    })
                });
                tr("Its text waits in the new chat.")
            }
            None => {
                self.add_document(Document::from_text(&task.text), window, cx);
                tr("Its text is in the new document.")
            }
        };
        let told = Notification::warning(tr("The first task wasn’t sent"));
        self.notify(told.body(format!("{reason} {place}")), cx);
    }
}

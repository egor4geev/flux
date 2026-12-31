//! The start page ([`Home`](super::structs::home::Home)) and the empty editor: when they show, what
//! takes them away, and what they are given to draw.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_agent::UserInput;
use flux_platform::paths::tilde;
use gpui::{
    AnyElement, App, Context, Div, Entity, PathPromptOptions, SharedString, Window, WindowBounds,
    point, prelude::*, px,
};

use super::windows::{open_project_window, open_window, project_window};
use super::{ShowHome, Workspace};
use crate::agents::{AgentStore, console::SessionRef};
use crate::base::agent_registry;
use crate::base::notifications::Notification;
use crate::frame::api::NewFile;
use crate::frame::start_screen::{
    self, AgentTask, PageWindow, StartPage, StartPageEvent, StartScreen,
};
use crate::i18n::{tr, trf};

/// How long a window that has just opened may look for its agent, and how often it is asked.
const AGENT_WAIT: Duration = Duration::from_secs(20);
const AGENT_LOOK: Duration = Duration::from_millis(80);

/// The start page's actions, registered on the window's root.
pub(super) fn home_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, _: &ShowHome, window, cx| this.toggle_home(window, cx)))
}

impl Workspace {
    /// The start page is on the screen: the user opened it, or the window has nothing else to show.
    pub(super) fn home_shown(&self) -> bool {
        self.home.open || self.nothing_open()
    }

    /// No project, no tabs, no tool windows.
    fn nothing_open(&self) -> bool {
        self.root.is_none()
            && self.tabs.is_empty()
            && !self.terminal_open
            && !self.git_open
            && !self.problems_open
            && !self.run.open
            && !self.debug.open
            && !self.flows_open
            && !self.library.open()
            && self.right_tool.is_none()
            && self.left_tool().is_none()
    }

    /// The mark in the title bar, the command: the start page comes over the window, or goes back
    /// to what was under it.
    fn toggle_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.leave_home(window, cx) {
            self.show_home(window, cx);
        }
    }

    /// The start page comes over the window, unless it is there already.
    pub(crate) fn show_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.home_shown() {
            return;
        }
        self.close_library(window, cx);
        self.home.open = true;
        self.home.page_shown = false;
        self.sync_covered(cx);
        // The page takes the keyboard once it is drawn.
        window.focus(&self.focus_handle);
        cx.notify();
    }

    /// The start page goes and what it covered comes back, with the keyboard. `true` — it was open.
    pub(crate) fn leave_home(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !std::mem::take(&mut self.home.open) {
            return false;
        }
        self.home.page_shown = false;
        self.sync_covered(cx);
        self.focus_active(window, cx);
        cx.notify();
        true
    }

    /// The start page in place of the title bar, the strips, the islands and the status bar.
    pub(super) fn render_home(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.redraw_with_shortcuts(window, cx);
        let page = self.start_page(window, cx);
        let over_window = !self.nothing_open();
        let windows = PageWindow::of(self.plugins.read(cx).tool_windows());
        page.update(cx, |page, _| page.set_surroundings(over_window, windows));
        if !std::mem::replace(&mut self.home.page_shown, true) {
            // After this frame: the other windows' projects can't be read while this one is drawn.
            let page = page.clone();
            cx.defer_in(window, move |this, window, cx| {
                let others = this.other_projects(cx);
                page.update(cx, |page, cx| page.shown(others, window, cx));
            });
        }
        page
    }

    /// The editor island with no tabs.
    pub(super) fn render_empty_editor(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.home.page_shown = false;
        self.redraw_with_shortcuts(window, cx);
        self.render_empty_center(window, cx)
    }

    /// The center left without tabs beside open areas: the same screen, without its hold on the
    /// strips, which the other areas still have.
    pub(super) fn render_empty_center(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let empty_project = self
            .tree_panel()
            .is_some_and(|tree| tree.read(cx).is_empty_project());
        let weak = cx.entity().downgrade();
        let new_file = move |window: &mut Window, cx: &mut App| {
            weak.update(cx, |this, cx| this.new_file_in_tree(window, cx))
                .ok();
        };
        let screen = StartScreen {
            notice: self.notice.as_ref(),
            loading: self.loading > 0,
            new_file: empty_project.then(|| Rc::new(new_file) as NewFile),
        };
        start_screen::render_empty_editor(screen, window, cx)
    }

    /// "New File…" of an empty project: the tree with a field for the name.
    fn new_file_in_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.tree_panel() else {
            return;
        };
        self.left.uncover_tree();
        self.left.set_tree(true);
        panel.update(cx, |panel, cx| panel.new_file(window, cx));
        cx.notify();
    }

    /// Shortcut hints are looked up along the focus path of the last drawn frame. When the screen
    /// appears (the last tab closed), that frame didn't have it, and the hints would stay empty
    /// until something else redraws the window: draw it once more. Callbacks for the next frame run
    /// before that frame is drawn, so this is scheduled from the drawing itself.
    fn redraw_with_shortcuts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.home.drawn {
            self.home.drawn = true;
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        // No tab strip meanwhile: the next tabs pop in.
        self.tab_strip.clear();
    }

    /// The window's start page, made at its first showing.
    fn start_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<StartPage> {
        if let Some((page, _)) = &self.home.page {
            return page.clone();
        }
        let store = self.claude.clone();
        let page = cx.new(|cx| StartPage::new(store, window, cx));
        let events = cx.subscribe_in(&page, window, Self::on_start_page_event);
        self.home.page = Some((page.clone(), events));
        page
    }

    /// The projects open in the other windows, with their agents and chats.
    fn other_projects(&self, cx: &App) -> Vec<(PathBuf, Entity<AgentStore>)> {
        cx.windows()
            .into_iter()
            .filter_map(|handle| handle.downcast::<Workspace>())
            // This window is being updated and can't be read: it isn't among them.
            .filter_map(|handle| {
                let workspace = handle.read(cx).ok()?;
                Some((workspace.root.clone()?, workspace.claude.clone()))
            })
            .collect()
    }

    fn on_start_page_event(
        &mut self,
        page: &Entity<StartPage>,
        event: &StartPageEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            StartPageEvent::Send(task) => self.send_task(task.clone(), page.clone(), window, cx),
            StartPageEvent::OpenChat { root, chat } => {
                let (agent, chat) = (agent_of(chat, cx), chat.clone());
                let opened =
                    self.with_project(root.clone(), window, cx, move |this, window, cx| {
                        this.when_agent_known(agent, window, cx, move |this, window, cx| {
                            this.open_session_ref(&chat, window, cx)
                        });
                    });
                if let Err(reason) = opened {
                    self.notify(Notification::warning(reason), cx);
                }
            }
            StartPageEvent::OpenInNewWindow(root) => match self.is_root(Some(root)) {
                // It has a window: this one.
                true => self.open_project(root.clone(), Vec::new(), window, cx),
                false if project_window(root, cx).is_some() => {
                    self.open_project(root.clone(), Vec::new(), window, cx)
                }
                false => {
                    open_project_window(root.clone(), Vec::new(), Some(window.bounds()), cx);
                }
            },
            StartPageEvent::PickProject => self.pick_project(window, cx),
            StartPageEvent::NewProject => self.new_project(window, cx),
            StartPageEvent::Forgotten(root) => self.forget_recent(root, cx),
            StartPageEvent::Leave => {
                self.leave_home(window, cx);
            }
        }
    }

    /// "Open Project": a folder from the system's dialog.
    fn pick_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            this.update_in(cx, |this, window, cx| {
                if let Some(folder) = paths.into_iter().next() {
                    this.open_project(folder, Vec::new(), window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn is_root(&self, root: Option<&PathBuf>) -> bool {
        match (&self.root, root) {
            (Some(open), Some(root)) => flux_platform::same_path(open, root),
            (None, None) => true,
            _ => false,
        }
    }

    /// `then` runs in the window of `root`: in this one if it has the project (or has none and
    /// takes it), else in the project's own, opened if need be. `Err` — why there is no such
    /// window. `None` is a window without a project.
    pub(super) fn with_project(
        &mut self,
        root: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
    ) -> Result<(), SharedString> {
        let root = root.map(|root| flux_platform::path_style::canonicalize(&root).unwrap_or(root));
        if let Some(root) = root.as_ref().filter(|root| !root.is_dir()) {
            return Err(trf("Folder not found: {0}", &[&tilde(root)]).into());
        }
        if self.is_root(root.as_ref()) {
            then(self, window, cx);
            return Ok(());
        }
        let known = root.as_deref().and_then(|root| project_window(root, cx));
        let handle = match (known, root) {
            (Some(handle), _) => Some(handle),
            (None, Some(root)) if self.root.is_none() => {
                self.open_project(root, Vec::new(), window, cx);
                then(self, window, cx);
                return Ok(());
            }
            (None, Some(root)) => open_project_window(root, Vec::new(), Some(window.bounds()), cx),
            (None, None) => {
                let mut bounds = window.bounds();
                bounds.origin += point(px(28.), px(28.));
                open_window(None, Vec::new(), WindowBounds::Windowed(bounds), cx)
            }
        };
        handle
            .and_then(|handle| {
                let done = handle.update(cx, |workspace, window, cx| {
                    window.activate_window();
                    then(workspace, window, cx);
                });
                #[cfg(feature = "scenario")]
                crate::app::scenario::target(handle.into());
                done.ok()
            })
            .ok_or_else(|| tr("The project’s window didn’t open").into())
    }

    /// `then` runs once the window knows whether `agent` is there — a window just opened looks for
    /// it first — and has its tabs back, so that what `then` opens stays in front.
    pub(super) fn when_agent_known(
        &mut self,
        agent: String,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let since = Instant::now();
            loop {
                let waits = this.update(cx, |this, cx| {
                    this.restoring
                        || this.loading > 0
                        || this.claude.read(cx).is_agent_checking(&agent)
                });
                match waits {
                    Err(_) => return,
                    Ok(true) if since.elapsed() < AGENT_WAIT => {
                        cx.background_executor().timer(AGENT_LOOK).await
                    }
                    Ok(_) => break,
                }
            }
            this.update_in(cx, then).ok();
        })
        .detach();
    }

    /// The task of the start page goes to a new chat of its project; the page hears what came of
    /// it, and keeps the text until it did go.
    fn send_task(
        &mut self,
        task: AgentTask,
        page: Entity<StartPage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let told = page.clone();
        let sent = self.with_project(task.project.clone(), window, cx, move |this, window, cx| {
            this.when_agent_known(
                task.agent.clone(),
                window,
                cx,
                move |this, _, cx| match this.start_task(task, cx) {
                    Ok(()) => told.update(cx, |page, cx| page.sent(cx)),
                    Err(reason) => told.update(cx, |page, cx| page.failed(reason, cx)),
                },
            );
        });
        if let Err(reason) = sent {
            page.update(cx, |page, cx| page.failed(reason, cx));
        }
    }

    /// A new chat with the task as its first message; its tab comes by itself
    /// ([`AgentStoreEvent::SessionAdded`](crate::agents::AgentStoreEvent::SessionAdded)) and takes
    /// the page away.
    pub(super) fn start_task(
        &mut self,
        task: AgentTask,
        cx: &mut Context<Self>,
    ) -> Result<(), SharedString> {
        let session = self.claude.update(cx, |store, cx| {
            // Not ready, it would still give a chat, with nobody to answer in it.
            let ready = store.is_agent_ready(&task.agent);
            ready.then(|| store.new_session_for(Some(&task.agent), None, cx))?
        });
        let Some(session) = session else {
            let name = agent_registry::display_name(&task.agent, cx);
            return Err(trf("{0} isn’t ready. Check it in Settings → Agents.", &[&name]).into());
        };
        session.update(cx, |session, cx| {
            if let Some(mode) = task.mode {
                session.set_mode(mode, cx);
            }
            let input = UserInput {
                text: task.text,
                images: Vec::new(),
                priority: None,
            };
            session.send(input, cx);
        });
        Ok(())
    }
}

/// The agent of a chat, by its id.
fn agent_of(chat: &SessionRef, cx: &App) -> String {
    match chat {
        SessionRef::Live(session) => session.read(cx).agent_id().as_str().to_string(),
        SessionRef::Saved(saved) => saved.agent_id.as_str().to_string(),
    }
}

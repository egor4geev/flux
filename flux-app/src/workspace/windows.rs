use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use flux_platform::paths::tilde;
use gpui::{
    App, AppContext, AsyncApp, Bounds, Context, Global, Pixels, Subscription, TitlebarOptions,
    Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowId, WindowOptions, point,
    px, size,
};

use super::structs::quitting::Quitting;
use super::{Processes, Quit, Source, Workspace};
use crate::base::dialog::Dialog;
use crate::base::keymap::KeyOs;
use crate::base::notifications::Notification;
use crate::base::settings::OpenProjectIn;
use crate::i18n::{tr, trf, trn};
use crate::project::state::{self, OpenProjects, SavedBounds};
use crate::{base::components as ui, project::recent};

/// A window's size when nothing else says it (the first launch, a project never opened).
const WINDOW_SIZE: (f32, f32) = (1240., 820.);

/// A new window opens this far right and down from the window it was opened from, as in macOS.
const CASCADE: f32 = 28.;

impl Workspace {
    // --- Projects and windows (part 10.1) ---

    /// Opens a project (a recent one, ⌘O with a folder), as JetBrains IDEs do: the window that has
    /// it comes forward; a window without a project takes it; otherwise it opens in this window or
    /// a new one, as Settings → System Settings → "Open project in" says (asking by default).
    /// `files` open in the project's window.
    pub(crate) fn open_project(
        &mut self,
        root: PathBuf,
        files: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = flux_platform::path_style::canonicalize(&root).unwrap_or(root);
        if !root.is_dir() {
            // A folder from the recent list may have disappeared since.
            let message = trf("Folder not found: {0}", &[&tilde(&root)]);
            return self.notify(Notification::warning(message), cx);
        }
        if self.root.as_ref() == Some(&root) {
            self.leave_home(window, cx);
            return self.open_paths(files, Source::Dialog, window, cx);
        }
        if let Some(handle) = project_window(&root, cx) {
            handle
                .update(cx, |workspace, window, cx| {
                    window.activate_window();
                    workspace.leave_home(window, cx);
                    workspace.open_paths(files, Source::Dialog, window, cx);
                })
                .ok();
            #[cfg(feature = "scenario")]
            crate::app::scenario::target(handle.into());
            return;
        }
        if self.root.is_none() {
            self.set_root(root.clone(), window, cx);
            self.saved_state = None;
            let state = state::load(&root);
            self.restore_state(state, files, Source::Dialog, window, cx);
            return cx.defer(|cx| remember_open_projects(None, cx));
        }
        match crate::base::settings::projects(cx).open_in {
            OpenProjectIn::Ask => self.ask_where_to_open(root, files, window, cx),
            OpenProjectIn::ThisWindow => self.open_in_this_window(root, files, window, cx),
            OpenProjectIn::NewWindow => {
                open_project_window(root, files, Some(window.bounds()), cx);
            }
        }
    }

    /// "Open Project": in this window, in a new one, or not at all; "Don't ask again" remembers the
    /// answer in the settings.
    fn ask_where_to_open(
        &mut self,
        root: PathBuf,
        files: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = root
            .file_name()
            .map_or_else(|| tilde(&root), |name| name.to_string_lossy().into_owned());
        let answer = crate::base::dialog::ask(
            Dialog::info(tr("Open Project"))
                .message(trf(
                    "Where would you like to open the project “{0}”?",
                    &[&name],
                ))
                .normal(tr("This Window"))
                .primary(tr("New Window"))
                .cancel(tr("Cancel"))
                .dont_ask_again(),
            window,
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let Some(answer) = answer.await else {
                return;
            };
            let open_in = match answer.button {
                0 => OpenProjectIn::ThisWindow,
                1 => OpenProjectIn::NewWindow,
                _ => return,
            };
            this.update_in(cx, |this, window, cx| {
                if answer.dont_ask_again {
                    crate::base::settings::update_projects(cx, |projects| {
                        projects.open_in = open_in
                    });
                }
                match open_in {
                    OpenProjectIn::ThisWindow => this.open_in_this_window(root, files, window, cx),
                    _ => {
                        open_project_window(root, files, Some(window.bounds()), cx);
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// "This Window": the current project closes as the window would — after the questions about
    /// running commands, Claude at work and unsaved documents, its state saved — and the window
    /// takes the other project with its own state. The old project's servers, sessions and
    /// terminals end with its [`Workspace`].
    fn open_in_this_window(
        &mut self,
        root: PathBuf,
        files: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let confirm = self.confirm_close_all(Processes::CloseProject, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if !confirm.await {
                return;
            }
            if this
                .update(cx, |this, cx| this.save_last_state(cx))
                .is_err()
            {
                return;
            }
            cx.update(|window, cx| {
                window.replace_root(cx, |window, cx| {
                    let mut workspace = Workspace::new(Some(root), files, window, cx);
                    // The other project's editor area fades in where this one's was.
                    workspace.fade_in = crate::base::motion::enabled().then(Instant::now);
                    workspace
                });
            })
            .ok();
        })
        .detach();
    }
}

impl Global for Quitting {}

/// Quit (⌘Q, the app menu; Exit on Windows).
pub(super) fn quit(_: &Quit, cx: &mut App) {
    start_quit(cx);
}

/// Whether closing the last project window quits Flux through [`start_quit`]: on Windows, where an
/// app ends with its last window (part 10.9). On macOS the window closes as any other does — with
/// no window left Flux quits after it (`main.rs`).
pub(super) fn last_window_quits(os: KeyOs) -> bool {
    os == KeyOs::Windows
}

/// Whether a project window other than `window` is open.
pub(super) fn other_project_windows(window: &Window, cx: &App) -> bool {
    let this = window.window_handle().window_id();
    cx.windows()
        .iter()
        .any(|handle| handle.window_id() != this && handle.downcast::<Workspace>().is_some())
}

/// A quit macOS asks for (part 10.5): Quit in the Dock or its menu, the end of the session. With
/// something to ask, Flux comes forward first — the question mustn't wait behind another app's
/// windows (a logout would stall out of sight).
pub(super) fn quit_requested(cx: &mut App) {
    let asks = cx
        .windows()
        .into_iter()
        .filter_map(|window| window.downcast::<Workspace>())
        .any(|handle| {
            handle.read(cx).is_ok_and(|workspace| {
                !workspace.running_processes(cx).is_empty()
                    || !workspace.claude.read(cx).working_sessions(cx).is_empty()
                    || workspace.tabs.iter().any(|tab| tab.item.is_modified(cx))
            })
        })
        || !crate::app::leftovers::detached().is_empty();
    // A scenario in the background leaves the keyboard with the app the user works in.
    #[cfg(feature = "scenario")]
    let asks = asks && !crate::app::scenario::background();
    if asks {
        cx.activate(true);
    }
    start_quit(cx);
}

/// Quit, or a quit macOS asks for (part 10.5): the windows go through their running commands,
/// Claude at work and unsaved documents in turn; declining in any of them cancels the quit — and
/// answers macOS's request "no", so a logout stops and Flux keeps running.
pub(super) fn start_quit(cx: &mut App) {
    start_quit_then(cx, |_| {});
}

/// Quits as ⌘Q does, to restart into an update (part 10.8): `cancelled` runs when the user keeps
/// Flux open in one of the questions (unsaved documents, running commands).
pub(crate) fn quit_to_update(cx: &mut App, cancelled: impl FnOnce(&mut App) + 'static) {
    start_quit_then(cx, cancelled);
}

fn start_quit_then(cx: &mut App, cancelled: impl FnOnce(&mut App) + 'static) {
    let quitting = cx.default_global::<Quitting>();
    // The review in progress answers macOS's request too.
    if quitting.0 {
        return;
    }
    quitting.0 = true;
    let windows: Vec<WindowHandle<Workspace>> = cx
        .windows()
        .into_iter()
        .filter_map(|window| window.downcast())
        .collect();
    cx.spawn(async move |cx| {
        let confirmed = confirm_processes(&windows, cx).await
            && confirm_windows(windows.clone(), cx).await
            && confirm_leftovers(&windows, cx).await;
        cx.update(|cx| {
            if confirmed {
                cx.quit();
            } else {
                cx.global_mut::<Quitting>().0 = false;
                cx.cancel_quit();
                cancelled(cx);
            }
        })
        .ok();
    })
    .detach();
}

/// Quitting with commands running in terminals or Claude at work in any window: one short
/// question for all of them, asked in the window in front (or the first busy one) — no list of
/// what runs where; the processes end with Flux.
pub(super) async fn confirm_processes(
    windows: &[WindowHandle<Workspace>],
    cx: &mut AsyncApp,
) -> bool {
    let busy: Vec<WindowHandle<Workspace>> = windows
        .iter()
        .copied()
        .filter(|handle| {
            handle
                .update(cx, |workspace, _, cx| workspace.has_running_work(cx))
                .unwrap_or(false)
        })
        .collect();
    let Some(&first) = busy.first() else {
        return true;
    };
    let active = cx
        .update(|cx| {
            cx.active_window()
                .and_then(|window| window.downcast::<Workspace>())
        })
        .ok()
        .flatten()
        .filter(|active| busy.contains(active));
    let answer = active.unwrap_or(first).update(cx, |_, window, cx| {
        window.activate_window();
        Dialog::warning(tr("Quit Flux?"))
            .message(tr("All running processes will be stopped."))
            .danger(tr("Quit"))
            .cancel(tr("Cancel"))
            .show(window, cx)
    });
    let Ok(answer) = answer else {
        return true;
    };
    answer.await == Some(0)
}

async fn confirm_windows(windows: Vec<WindowHandle<Workspace>>, cx: &mut AsyncApp) -> bool {
    for handle in windows {
        let confirm = handle.update(cx, |workspace, window, cx| {
            workspace.confirm_close_all(Processes::Asked, window, cx)
        });
        // The window was closed in the meantime: there is nothing to ask about.
        let Ok(confirm) = confirm else {
            continue;
        };
        if !confirm.await {
            return false;
        }
    }
    true
}

/// Processes started from Flux that have left it (a daemon a terminal command started: a container
/// VM manager, a build daemon) keep running after Flux quits, and macOS shows Flux in the Dock as
/// open until they end ([`crate::app::leftovers`]): the user decides whether they end with Flux.
async fn confirm_leftovers(windows: &[WindowHandle<Workspace>], cx: &mut AsyncApp) -> bool {
    let leftovers = crate::app::leftovers::detached();
    if leftovers.is_empty() {
        return true;
    }
    let message = trn(
        leftovers.len(),
        "{n} background process started from Flux is still running. Until it ends, the Dock shows Flux as open.",
        "{n} background processes started from Flux are still running. Until they end, the Dock shows Flux as open.",
    );
    // The window in front, if it is a project window.
    let active = cx
        .update(|cx| {
            cx.active_window()
                .and_then(|window| window.downcast::<Workspace>())
        })
        .ok()
        .flatten();
    let Some(handle) = active.or_else(|| windows.first().copied()) else {
        return true;
    };
    let answer = handle.update(cx, |_, window, cx| {
        window.activate_window();
        Dialog::warning(tr("Leave processes running?"))
            .message(message)
            .danger(tr("Terminate"))
            .normal(tr("Leave Running"))
            .cancel(tr("Cancel"))
            .show(window, cx)
    });
    let Ok(answer) = answer else {
        return true;
    };
    match answer.await {
        Some(0) => {
            // The grace period for a real background daemon must not block
            // painting or event delivery while Flux waits for it to exit.
            cx.background_executor()
                .spawn(async move {
                    crate::app::leftovers::terminate(&leftovers);
                })
                .await;
            true
        }
        Some(1) => true,
        _ => false,
    }
}

// --- Windows (part 10.1) ---

/// A Flux window: the project `root` (`None` — the start screen) with `files` in tabs, at `bounds`.
pub(crate) fn open_window(
    root: Option<PathBuf>,
    files: Vec<PathBuf>,
    bounds: WindowBounds,
    cx: &mut App,
) -> Option<WindowHandle<Workspace>> {
    open_window_with(root, files, bounds, true, cx)
}

/// [`open_window`]; `focus` — it becomes the key window (otherwise it opens without taking the
/// keyboard, behind the window the user works in).
fn open_window_with(
    root: Option<PathBuf>,
    files: Vec<PathBuf>,
    bounds: WindowBounds,
    focus: bool,
    cx: &mut App,
) -> Option<WindowHandle<Workspace>> {
    // A custom title bar on a glass window frame: the system title bar is transparent, the traffic
    // lights are centered in the title bar (at the interface scale), and the desktop behind the
    // window is blurred.
    let options = WindowOptions {
        window_bounds: Some(bounds),
        titlebar: Some(TitlebarOptions {
            title: Some("Flux".into()),
            appears_transparent: true,
            traffic_light_position: Some(crate::base::ui_scale::traffic_lights(
                crate::base::settings::ui_scale(cx),
            )),
        }),
        window_background: WindowBackgroundAppearance::Blurred,
        window_min_size: Some(size(px(720.), px(480.))),
        focus,
        ..Default::default()
    };
    #[cfg(feature = "scenario")]
    let options = crate::app::scenario::window_options(options);
    match cx.open_window(options, |window, cx| {
        // The look and the interface scale (part 10.4) before the first frame.
        ui::apply_window_style(window, cx);
        crate::base::ui_scale::apply(window, cx);
        cx.new(|cx| Workspace::new(root, files, window, cx))
    }) {
        Ok(handle) => {
            // A scenario's steps go to the window opened last (one opened in the background
            // isn't the user's).
            #[cfg(feature = "scenario")]
            if focus {
                crate::app::scenario::window_opened(handle.into());
            }
            Some(handle)
        }
        Err(error) => {
            eprintln!("flux: can't open a window: {error}");
            None
        }
    }
}

/// A new window for a project ("New Window"): where the project's window was last, or a step down
/// and right from `near` (the window it is opened from).
pub(crate) fn open_project_window(
    root: PathBuf,
    files: Vec<PathBuf>,
    near: Option<Bounds<Pixels>>,
    cx: &mut App,
) -> Option<WindowHandle<Workspace>> {
    let saved = state::load(&root).and_then(|state| state.bounds);
    let bounds = window_bounds(saved, near, cx);
    open_window(Some(root), files, bounds, cx)
}

/// A project's window opened in the background (remote work, API 0.6: a plugin starts a session
/// in a project no window has): where it was last, not the key window, the app not activated —
/// the user's app keeps the keyboard and their Space stays.
pub(crate) fn open_project_window_in_background(
    root: PathBuf,
    cx: &mut App,
) -> Option<WindowHandle<Workspace>> {
    let saved = state::load(&root).and_then(|state| state.bounds);
    let bounds = window_bounds(saved, None, cx);
    open_window_with(Some(root), Vec::new(), bounds, false, cx)
}

/// The windows Flux starts with: the project of the command line (with its files), or, launched
/// without one (from the Dock, the Finder), the projects open when it quit — the one in front last,
/// so it stays in front (Settings → System Settings → "Reopen projects on startup"); otherwise the
/// start screen. Returns the window in front.
pub(crate) fn open_startup_windows(
    root: Option<PathBuf>,
    files: Vec<PathBuf>,
    cx: &mut App,
) -> Option<WindowHandle<Workspace>> {
    if root.is_some() || !files.is_empty() {
        let saved = root
            .as_deref()
            .and_then(state::load)
            .and_then(|state| state.bounds);
        let bounds = window_bounds(saved, None, cx);
        return open_window(root, files, bounds, cx);
    }
    let open = if crate::base::settings::projects(cx).reopen {
        state::open_projects()
    } else {
        OpenProjects::default()
    };
    let roots: Vec<PathBuf> = open
        .roots
        .into_iter()
        .filter(|root| root.is_dir())
        .collect();
    if roots.is_empty() {
        let bounds = window_bounds(None, None, cx);
        return open_window(None, Vec::new(), bounds, cx);
    }
    let mut front = None;
    for root in roots.iter().rev() {
        let saved = state::load(root).and_then(|state| state.bounds);
        let bounds = window_bounds(saved, None, cx);
        if let Some(handle) = open_window(Some(root.clone()), Vec::new(), bounds, cx) {
            front = Some(handle);
        }
    }
    // The window that had the keyboard, if it isn't the front one already.
    if let Some(active) = open.active.filter(|active| Some(active) != roots.first())
        && let Some(handle) = project_window(&active, cx)
    {
        handle
            .update(cx, |_, window, _| window.activate_window())
            .ok();
        #[cfg(feature = "scenario")]
        crate::app::scenario::target(handle.into());
        front = Some(handle);
    }
    front
}

/// Where a window opens: the saved frame when it is still on a screen and not right on top of
/// another Flux window (then a step down and right from it), else a step from `near`, else the
/// middle of the main screen.
fn window_bounds(
    saved: Option<SavedBounds>,
    near: Option<Bounds<Pixels>>,
    cx: &mut App,
) -> WindowBounds {
    let cascade = |frame: Bounds<Pixels>| Bounds {
        origin: frame.origin + point(px(CASCADE), px(CASCADE)),
        size: frame.size,
    };
    let on_screen = |frame: &Bounds<Pixels>, cx: &App| {
        cx.displays()
            .iter()
            .any(|display| display.bounds().intersects(frame))
    };
    if let Some(saved) = saved
        && on_screen(&saved.frame(), cx)
    {
        // `near` too: the window opening this one is being updated, `window_frames` can't read it.
        let taken = window_frames(cx).iter().chain(near.as_ref()).any(|frame| {
            (frame.origin.x - saved.frame().origin.x).abs() < px(4.)
                && (frame.origin.y - saved.frame().origin.y).abs() < px(4.)
        });
        if !taken {
            return saved.to_window();
        }
        let frame = cascade(saved.frame());
        return WindowBounds::Windowed(frame);
    }
    if let Some(near) = near
        && on_screen(&cascade(near), cx)
    {
        return WindowBounds::Windowed(cascade(near));
    }
    let (width, height) = WINDOW_SIZE;
    WindowBounds::Windowed(Bounds::centered(None, size(px(width), px(height)), cx))
}

/// The frames of the Flux windows that can be read now (the one being updated can't).
fn window_frames(cx: &mut App) -> Vec<Bounds<Pixels>> {
    cx.windows()
        .into_iter()
        .filter_map(|handle| handle.update(cx, |_, window, _| window.bounds()).ok())
        .collect()
}

/// The window that has the project open (other than the one being updated, which can't be read).
/// Remembers the project as the most recent one, for Flux's lists and for macOS (the Dock menu).
pub(super) fn record_recent(root: &Path, cx: &App) -> Vec<PathBuf> {
    if recent::tells_the_system() {
        cx.add_recent_document(root);
    }
    recent::record(root)
}

/// The recent projects for a new window, its own first.
pub(super) fn recent_projects(root: Option<&Path>, cx: &App) -> Vec<PathBuf> {
    root.map_or_else(recent::load, |root| record_recent(root, cx))
}

/// Runs `f` on the workspace of the active window (or the first one), after the current update.
pub(crate) fn in_active_workspace(
    cx: &mut App,
    f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) {
    let window = (cx.active_window().into_iter())
        .chain(cx.windows())
        .find_map(|window| window.downcast::<Workspace>());
    if let Some(window) = window {
        cx.defer(move |cx| {
            window.update(cx, f).ok();
        });
    }
}

pub(crate) fn project_window(root: &Path, cx: &App) -> Option<WindowHandle<Workspace>> {
    cx.windows()
        .into_iter()
        .filter_map(|handle| handle.downcast::<Workspace>())
        .find(|handle| {
            handle.read(cx).is_ok_and(|workspace| {
                // On Windows `C:\Proj` and `c:\proj` are one project: one window.
                workspace
                    .root
                    .as_deref()
                    .is_some_and(|open| flux_platform::same_path(open, root))
            })
        })
}

/// Remembers which project windows are open, front to back, for "Reopen projects on startup";
/// `closing` — a window on its way out, left out.
pub(crate) fn remember_open_projects(closing: Option<WindowId>, cx: &mut App) {
    let mut windows = cx.window_stack().unwrap_or_default();
    for handle in cx.windows() {
        if !windows.contains(&handle) {
            windows.push(handle);
        }
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    for handle in windows {
        if Some(handle.window_id()) == closing {
            continue;
        }
        let Some(handle) = handle.downcast::<Workspace>() else {
            continue;
        };
        let Ok(workspace) = handle.read(cx) else {
            continue;
        };
        if let Some(root) = &workspace.root
            && !roots.contains(root)
        {
            roots.push(root.clone());
        }
    }
    let active = roots.first().cloned();
    state::set_open_projects(&OpenProjects { roots, active });
}

/// Flux quits: every window saves its project's state, and the open project windows are
/// remembered. With no window left (the last one closed, which quits Flux), what that window
/// remembered stays.
pub(super) fn save_windows(cx: &mut App) {
    let windows: Vec<WindowHandle<Workspace>> = cx
        .windows()
        .into_iter()
        .filter_map(|handle| handle.downcast())
        .collect();
    if windows.is_empty() {
        return;
    }
    for handle in windows {
        handle
            .update(cx, |workspace, _, cx| workspace.save_last_state(cx))
            .ok();
    }
    remember_open_projects(None, cx);
}

impl Workspace {
    /// The keyboard went to something that isn't on screen, or what had it is gone. If that is still
    /// so after a moment (a tab may be opening), the window itself takes it: its shortcuts always work.
    pub(super) fn keep_keyboard(&self, window: &Window, cx: &mut Context<Self>) {
        const MOMENT: Duration = Duration::from_millis(150);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(MOMENT).await;
            this.update_in(cx, |this, window, _| {
                // Everything drawn is inside the window's own key context.
                if window.context_stack().is_empty() {
                    window.focus(&this.focus_handle);
                }
            })
            .ok();
        })
        .detach();
    }

    /// The window's own events: macOS's appearance, activation (files changed meanwhile; the state
    /// saved on leaving), the frame (saved with the state), the keyboard left without a place.
    pub(super) fn window_subscriptions(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        vec![
            cx.observe_window_appearance(window, |_, _, cx| {
                crate::base::theme::system_appearance_changed(cx)
            }),
            // Files may have changed while the window was inactive (git in a terminal, another
            // editor): the watcher reports them, and a refresh on return makes sure.
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    // Another Flux that quit may have given ⌘Esc back to macOS.
                    crate::app::system_shortcuts::claim();
                    crate::base::theme::system_accent_may_have_changed(cx);
                    this.git.update(cx, |git, cx| git.refresh(cx));
                    this.sync_documents(None, cx);
                    // The window in front is the one to come back in front after a restart.
                    cx.defer(|cx| remember_open_projects(None, cx));
                } else {
                    // The carets and the scroll aren't watched: leaving the window saves them.
                    this.save_state(cx);
                }
            }),
            // The status in Flux came or went: its item of the status bar with it, in every window.
            cx.observe_global::<flux_base::membership::Membership>(|_, cx| cx.notify()),
            // The sites every board may open, and whether the user keeps such a list.
            cx.observe_global::<flux_board::SharedSites>(|this, cx| this.refresh_shared_sites(cx)),
            cx.observe_global::<flux_base::settings::Settings>(|this, cx| {
                this.refresh_shared_sites(cx)
            }),
            cx.on_focus_lost(window, |this, window, cx| this.keep_keyboard(window, cx)),
            cx.observe_window_bounds(window, |this, window, cx| {
                this.window_bounds = Some(window.window_bounds());
                this.schedule_state_save(cx);
            }),
        ]
    }
}

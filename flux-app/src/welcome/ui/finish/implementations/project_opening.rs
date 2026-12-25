use std::path::PathBuf;

use gpui::{App, Context, PathPromptOptions, Window, WindowBounds, WindowHandle, px, size};

use crate::welcome::ui::agents::front_workspace;
use crate::welcome::ui::guide::WelcomeGuide;
use crate::workspace::{self, Workspace};

/// The size of a start window opened from the slide, as a new Flux window gets one.
const START_WINDOW: (f32, f32) = (1240., 820.);

/// Open Folder…: the system's folder panel; the chosen folder opens as a project and the guide
/// closes.
pub fn open_folder(window: &mut Window, cx: &mut Context<WelcomeGuide>) {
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
        let Some(root) = paths.into_iter().next() else {
            return;
        };
        this.update_in(cx, |guide, window, cx| {
            open_project(root, cx);
            guide.close(window, cx);
        })
        .ok();
    })
    .detach();
}

/// Opens a project as the Flux window in front opens one (the window that has it comes forward,
/// an empty window takes it, otherwise as Settings → System says); with no Flux window — the guide
/// alone, on the first launch — in a new one.
pub(in crate::welcome::ui::finish) fn open_project(root: PathBuf, cx: &mut App) {
    match front_workspace(cx) {
        Some(handle) => {
            // The click comes while the guide's window is being updated: the other window after it.
            cx.defer(move |cx| {
                handle
                    .update(cx, |workspace, window, cx| {
                        window.activate_window();
                        workspace.open_project(root, Vec::new(), window, cx);
                    })
                    .ok();
            });
        }
        None => {
            workspace::open_project_window(root, Vec::new(), None, cx);
        }
    }
}

/// Start a New Project: the form of the start page, in the Flux window in front.
pub(in crate::welcome::ui::finish) fn new_project(
    guide: &mut WelcomeGuide,
    window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
) {
    leave_for(guide, window, cx, |_, window, cx| {
        window.dispatch_action(Box::new(workspace::NewProject), cx);
    });
}

/// Start Screen: the start page of the Flux window in front.
pub(in crate::welcome::ui::finish) fn start_screen(
    guide: &mut WelcomeGuide,
    window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
) {
    leave_for(guide, window, cx, Workspace::show_home);
}

/// The guide closes and `then` runs in the Flux window in front, or in a new one with the start page
/// when there is none: the guide alone, on the first launch.
fn leave_for(
    guide: &mut WelcomeGuide,
    window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
    then: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) {
    let target = front_workspace(cx).or_else(|| open_start_window(cx));
    guide.close(window, cx);
    // After this update: the other window can't be updated from the guide's.
    cx.defer(move |cx| {
        let Some(target) = target else {
            return;
        };
        target
            .update(cx, |workspace, window, cx| {
                window.activate_window();
                then(workspace, window, cx);
            })
            .ok();
    });
}

/// A Flux window with the start screen, where a new window opens.
fn open_start_window(cx: &mut App) -> Option<WindowHandle<Workspace>> {
    let (width, height) = START_WINDOW;
    let bounds = gpui::Bounds::centered(None, size(px(width), px(height)), cx);
    workspace::open_window(None, Vec::new(), WindowBounds::Windowed(bounds), cx)
}

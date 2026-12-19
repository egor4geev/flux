use std::path::PathBuf;

use gpui::{App, Context, PathPromptOptions, Window, WindowBounds, px, size};

use crate::welcome::ui::claude::front_workspace;
use crate::welcome::ui::guide::WelcomeGuide;
use crate::workspace;

/// The size of a start window opened from the slide, as a new Flux window gets one.
const START_WINDOW: (f32, f32) = (1240., 820.);

/// Open Folder…: the system's folder panel; the chosen folder opens as a project and the guide
/// closes.
pub(in crate::welcome::ui::finish) fn open_folder(
    window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
) {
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

/// A Flux window with the start screen, where a new window opens.
pub(in crate::welcome::ui::finish) fn open_start_window(cx: &mut App) {
    let (width, height) = START_WINDOW;
    let bounds = gpui::Bounds::centered(None, size(px(width), px(height)), cx);
    workspace::open_window(None, Vec::new(), WindowBounds::Windowed(bounds), cx);
}

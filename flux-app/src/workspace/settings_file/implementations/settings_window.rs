//! Opening the settings file in a workspace window.

use gpui::{App, Context, Window};

use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::settings;
use crate::i18n::tr;
use crate::workspace::{Location, Workspace};

impl Workspace {
    /// Opens `settings.json` in a tab of the window and selects `place` (a line and the columns of a
    /// key, 0-based); without it, the place the file broke at, or its start. A file that isn't there
    /// yet, or is an older Flux's, is written first.
    pub(crate) fn open_settings_file(
        &mut self,
        place: Option<(usize, usize, usize)>,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        let Some(path) = settings::file_path(cx) else {
            let notification =
                Notification::info(tr("Settings aren't saved to a file in this session"))
                    .group(NotificationGroup::General);
            return self.notify(notification, cx);
        };
        // An older Flux's file would show what isn't in use: a theme that gave way, no new keys.
        if !path.exists() || settings::file_outdated(cx) {
            settings::save_file(cx);
        }
        let error = settings::file_error(cx).filter(|error| error.line > 0);
        let (line, start, end) = place
            .or_else(|| {
                error.map(|error| {
                    let column = error.column.saturating_sub(1);
                    (error.line - 1, column, column)
                })
            })
            .unwrap_or_default();
        let location = Location {
            path,
            line,
            start,
            end,
        };
        self.open_location(location, true, window, cx);
    }

    /// The active window's workspace, or the first one when none is active (a scenario in the
    /// background, every window minimized).
    pub(crate) fn workspace_window(cx: &App) -> Option<gpui::WindowHandle<Workspace>> {
        cx.active_window()
            .into_iter()
            .chain(cx.windows())
            .find_map(|window| window.downcast::<Workspace>())
    }
}
pub(in crate::workspace::settings_file) fn workspace_windows(
    cx: &App,
) -> Vec<gpui::WindowHandle<Workspace>> {
    cx.windows()
        .into_iter()
        .filter_map(|window| window.downcast::<Workspace>())
        .collect()
}

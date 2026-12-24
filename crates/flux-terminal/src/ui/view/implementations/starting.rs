//! Starting what a terminal runs, the first time and again.

use std::path::Path;
use std::time::Instant;

use flux_term::{Terminal, TerminalEvents, TerminalOptions, login_shell};
use gpui::{App, Context, Window};

use crate::api::{SpawnSpec, TerminalViewEvent};
use crate::model::palette::palette;
use crate::model::start_failure::StartFailure;
use crate::ui::view::TerminalView;
use flux_base::theme::Theme;

impl TerminalView {
    /// Starts what `spec` says on a new PTY. The error's text says why it can't
    /// ([`StartFailure`]); the PTY itself would start the shell elsewhere without a word when its folder is gone.
    pub(in crate::ui::view) fn start(
        spec: &SpawnSpec,
        cx: &App,
    ) -> std::io::Result<(Terminal, TerminalEvents)> {
        if let Some(folder) = spec.cwd.as_deref().filter(|folder| !folder.is_dir()) {
            return Err(StartFailure::NoFolder(folder.to_path_buf()).into_error());
        }
        let command = spec.command.clone().unwrap_or_else(login_shell);
        let program = command.0.clone();
        let options = TerminalOptions {
            command: Some(command),
            cwd: spec.cwd.clone(),
            env: spec.env.clone(),
            palette: palette(Theme::get(cx)),
            ..TerminalOptions::default()
        };
        Terminal::spawn(options)
            .map_err(|error| StartFailure::of_program(&program, &error).into_error())
    }

    /// Restart: what has ended runs again in its pane, in the folder it was last in.
    pub(in crate::ui::view) fn restart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.exited.is_none() {
            return;
        }
        let mut spec = self.spec.clone();
        // A shell comes back where it was; a command starts where it was told to.
        if spec.command.is_none()
            && let Some(cwd) = self.cwd.clone().filter(|cwd| Path::is_dir(cwd))
        {
            spec.cwd = Some(cwd);
        }
        window.focus(&self.focus_handle);
        let (terminal, events) = match Self::start(&spec, cx) {
            Ok(started) => started,
            Err(error) => {
                self.restart_error = Some(error.to_string().into());
                return cx.notify();
            }
        };
        self.terminal = terminal;
        self._events = Self::listen(events, cx);
        self.cwd = spec.cwd;
        self.exited = None;
        self.restart_error = None;
        self.running = false;
        self.process_name = None;
        self.title = None;
        self.marked_text = None;
        self.started = Instant::now();
        self.process_refresh = None;
        self.links = Default::default();
        self.stop_scroll_glide();
        crate::ui::search::output_changed(self, cx);
        self.restart_blink(window, cx);
        cx.emit(TerminalViewEvent::TitleChanged);
    }
}

//! The Window Playground: plugin windows made of the parts Flux's own windows are made of (API
//! 0.12) — the manual check of the looks, and an example to copy from. A large window with sections
//! and pages of settings ([`workplace`]), another over the landscape with a list and a page to
//! write on ([`notebook`]), a list of tasks and files in the left island ([`tasks`]). Nothing is
//! saved or sent.

mod notebook;
mod tasks;
mod workplace;

use flux_plugin_api::host::ui;
use flux_plugin_api::{CommandContext, Event, Plugin, register_plugin};

struct Playground {
    workplace: workplace::State,
    notebook: notebook::State,
    tasks: tasks::State,
}

impl Plugin for Playground {
    fn new() -> Self {
        Self {
            workplace: workplace::State::default(),
            notebook: notebook::State::new(),
            tasks: tasks::State::default(),
        }
    }

    fn run_command(&mut self, command: &str, _: &CommandContext) {
        match command {
            "open-workplace" => ui::show(workplace::WINDOW),
            "open-notebook" => ui::show(notebook::WINDOW),
            "open-tasks" => ui::show(tasks::WINDOW),
            _ => {}
        }
    }

    fn on_event(&mut self, event: Event) {
        match event {
            Event::ToolWindowShown(window) => match window.as_str() {
                workplace::WINDOW => self.workplace.render(),
                notebook::WINDOW => self.notebook.render(),
                notebook::SEND => self.notebook.render_send(),
                tasks::WINDOW => self.tasks.render(),
                _ => {}
            },
            Event::Ui(input) => match input.window.as_str() {
                workplace::WINDOW => self.workplace.on_input(&input.element, &input.event),
                notebook::WINDOW => self.notebook.on_input(&input.element, &input.event),
                notebook::SEND => self.notebook.on_send(&input.element, &input.event),
                tasks::WINDOW => self.tasks.on_input(&input.element, &input.event),
                _ => {}
            },
            _ => {}
        }
    }
}

register_plugin!(Playground);

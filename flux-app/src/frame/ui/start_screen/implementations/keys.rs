//! The keyboard: ⇥ around the page, ← and → between the lists, ↑ and ↓ in a list, ↵ does what is
//! under the ring, Esc goes back to the window.

use gpui::Focusable;
use gpui::{Context, KeyDownEvent, Window, actions};

use crate::agents;
use crate::frame::ui::start_screen::{Shelf, StartPage, StartPageEvent, Stop};
use crate::workspace::OpenProject;

actions!(
    start_page,
    [
        /// "Another Folder…" of the task's project menu.
        ChooseTaskFolder,
    ]
);

impl StartPage {
    pub(super) fn on_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = &event.keystroke;
        let plain = !keys.modifiers.modified();
        let shift = keys.modifiers.shift && keys.modifiers.number_of_modifiers() == 1;
        let in_field = self.field.focus_handle(cx).is_focused(window);
        let stop = if in_field { Stop::Field } else { self.stop };
        match (keys.key.as_str(), stop) {
            ("tab", _) if plain || shift => self.step(stop, !shift, window, cx),
            ("escape", _) if plain && self.over_window => cx.emit(StartPageEvent::Leave),
            ("enter", Stop::Field) if plain => self.send(cx),
            ("enter" | "space", _) if plain && !in_field => self.press(stop, window, cx),
            ("left" | "right", Stop::Shelf) if plain => {
                let shelf = match self.shelf {
                    Shelf::Chats => Shelf::Projects,
                    Shelf::Projects => Shelf::Chats,
                };
                self.show_shelf(shelf, cx);
            }
            ("down", Stop::Shelf | Stop::OpenProject | Stop::NewProject)
                if plain && self.row_count() > 0 =>
            {
                self.stop = Stop::List;
                self.row = 0;
            }
            ("up", Stop::List) if plain && self.row == 0 => self.stop = Stop::Shelf,
            ("up", Stop::List) if plain => self.row -= 1,
            ("down", Stop::List) if plain => {
                self.row = (self.row + 1).min(self.row_count().saturating_sub(1));
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn step(&mut self, from: Stop, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let has_agent = self.task_agent(cx).is_some();
        let has_rows = self.row_count() > 0;
        let next = from.step(forward, |stop| match stop {
            Stop::Mode => has_agent,
            Stop::List => has_rows,
            _ => true,
        });
        if next == Stop::Field {
            return self.focus_field(window, cx);
        }
        self.stop = next;
        window.focus(&self.focus);
    }

    fn press(&mut self, stop: Stop, window: &mut Window, cx: &mut Context<Self>) {
        match stop {
            Stop::Field | Stop::Shelf => {}
            Stop::Agent if self.task_agent(cx).is_none() => {
                window.dispatch_action(Box::new(agents::OpenSettings), cx);
            }
            Stop::Project | Stop::Agent | Stop::Mode => self.open_choice(stop, window, cx),
            Stop::OpenProject => cx.emit(StartPageEvent::PickProject),
            Stop::NewProject => cx.emit(StartPageEvent::NewProject),
            Stop::List => self.open_row(self.row, window, cx),
        }
    }

    /// A row of the list in sight: its chat, or its project.
    pub(super) fn open_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.row = index;
        match self.shelf {
            Shelf::Chats => {
                if let Some(row) = self.chats.get(index) {
                    cx.emit(StartPageEvent::OpenChat {
                        root: row.root.clone(),
                        chat: row.chat.clone(),
                    });
                }
            }
            Shelf::Projects => {
                if let Some(project) = self.projects.get(index).filter(|project| !project.missing) {
                    let open = OpenProject(project.root.clone());
                    window.dispatch_action(Box::new(open), cx);
                }
            }
        }
    }
}

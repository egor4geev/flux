//! Where the program stands, shown in the code: its line and what the variables of the lines hold.

use std::path::{Path, PathBuf};

use flux_dap::{Place, ScopeKind};
use gpui::{App, Context, Entity, Window};

use super::Workspace;
use crate::debug::Session;
use crate::debug::api::BreakpointPlace;
use crate::debug::inline_values::{Held, inline_values};
use crate::editor::Editor;
use crate::editor::api::{ExecutionMark, InlineValue};
use crate::i18n::tr;

impl Workspace {
    /// The file with the line of the call in front opens at that line. The caret comes to it when the
    /// user has `asked` for the code itself; else whoever types beside the file goes on typing there.
    pub(super) fn go_to_execution(
        &mut self,
        asked: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.follow_execution(cx);
        let Some((place, _)) = self.debug.shown.clone() else {
            return;
        };
        // A call of a library may name a file that isn't here.
        let mut editors = self.editors(cx).into_iter();
        let open = editors.any(|editor| self.execution_in(&editor, cx).is_some());
        if !open && !place.path.is_file() {
            return;
        }
        let writes = asked || self.keyboard_goes_to(&place.path, window, cx);
        self.open_and(place.path.clone(), writes, window, cx, move |this, cx| {
            let Some(editor) = this.active_editor() else {
                return;
            };
            this.mark_execution(&editor, cx);
            editor.update(cx, |editor, cx| {
                if writes && let Some(mark) = editor.execution() {
                    let caret = editor.position(mark.line, place.column);
                    editor.click_caret(caret, cx);
                }
                editor.show_execution(cx);
            });
        });
    }

    /// The keyboard comes along with the file: from an editor, and from what the file hides — a chat, a
    /// terminal, automations. It would stay out of sight there.
    fn keyboard_goes_to(&self, path: &Path, window: &Window, cx: &App) -> bool {
        if self.covered() {
            return true;
        }
        match self.active_editor() {
            Some(editor) => editor.read(cx).is_focused(window),
            None => self.typing_in_active_tab(window, cx) && self.hides_active_tab(path, cx),
        }
    }

    /// The file comes over the tab in front, not beside it in another area.
    fn hides_active_tab(&self, path: &Path, cx: &App) -> bool {
        let front = self.tabs.get(self.active).map(|tab| tab.area);
        self.index_of_text(path, cx)
            .is_none_or(|there| self.areas.folded() || Some(self.tabs[there].area) == front)
    }

    /// The file would come over what the user is busy with: a chat, a terminal, automations — what they
    /// type would be lost. The capsule and the panel tell of the stop.
    pub(super) fn is_busy_elsewhere(&self, window: &Window, cx: &App) -> bool {
        if self.covered() {
            return true;
        }
        let tab = self.tabs.get(self.active);
        let Some(tab) = tab.filter(|tab| tab.item.editor().is_none()) else {
            return false;
        };
        if !tab.item.contains_focused(window, cx) {
            return false;
        }
        let session = self.debug.debugger.read(cx).session();
        let place = session.and_then(|session| session.execution());
        place.is_none_or(|(place, _)| self.hides_active_tab(&place.path, cx))
    }

    /// Brings the lines and the values in the code up to the session.
    pub(super) fn follow_execution(&mut self, cx: &mut Context<Self>) {
        let session = self.debug.debugger.read(cx).session();
        let now = session.and_then(|session| session.execution());
        let moved = self.debug.shown != now;
        self.debug.shown = now;
        for editor in self.editors(cx) {
            match moved {
                true => self.mark_execution(&editor, cx),
                // The line stays where the edits have moved it.
                false => self.show_values(&editor, cx),
            }
        }
    }

    /// The line where the program stands, if it is in this text.
    pub(super) fn mark_execution(&mut self, editor: &Entity<Editor>, cx: &mut Context<Self>) {
        let here = self.execution_in(editor, cx);
        let mark = here.map(|(place, top)| ExecutionMark {
            line: place.line,
            top,
        });
        editor.update(cx, |editor, cx| editor.set_execution(mark, cx));
        self.show_values(editor, cx);
    }

    fn execution_in(&mut self, editor: &Entity<Editor>, cx: &App) -> Option<(Place, bool)> {
        let (place, top) = self.debug.shown.clone()?;
        let path = editor.read(cx).document().path()?;
        let same = path == place.path || self.real_path(path) == self.real_path(&place.path);
        same.then_some((place, top))
    }

    /// Where the links of a path lead.
    fn real_path(&mut self, path: &Path) -> PathBuf {
        if let Some(real) = self.debug.real_paths.get(path) {
            return real.clone();
        }
        let real = super::canonical(path);
        let known = &mut self.debug.real_paths;
        known.insert(path.to_path_buf(), real.clone());
        real
    }

    fn show_values(&mut self, editor: &Entity<Editor>, cx: &mut Context<Self>) {
        let here = self.execution_in(editor, cx);
        let session = self.debug.debugger.read(cx).session();
        let values = match (here, session) {
            (Some((place, _)), Some(session)) => values_in(editor, &place, session, cx),
            _ => Vec::new(),
        };
        editor.update(cx, |editor, cx| editor.set_inline_values(values, cx));
    }

    /// ⌥F9.
    pub(super) fn run_to_caret(&mut self, cx: &mut Context<Self>) {
        let live = self.debug.debugger.read(cx).is_live();
        let place = self
            .active_editor()
            .and_then(|editor| super::debug::caret_place(&editor, cx));
        let Some(BreakpointPlace { path, line }) = place.filter(|_| live) else {
            return cx.propagate();
        };
        self.debug
            .debugger
            .update(cx, |debugger, _| debugger.run_to(&path, line));
    }

    /// ⌃⇧D: debugs what the caret stands in.
    pub(super) fn debug_at_caret(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let target = self.run.marks.read(cx).at_caret(&editor, cx);
        cx.spawn_in(window, async move |this, cx| {
            let target = target.await;
            this.update_in(cx, |this, window, cx| match target {
                Some(target) => {
                    let tests = target.test.into_iter().collect();
                    this.debug_config(target.config, tests, window, cx)
                }
                None => editor.update(cx, |editor, cx| {
                    editor.show_status(tr("Nothing to debug at the caret").into(), cx)
                }),
            })
            .ok();
        })
        .detach();
    }

    /// The item of the menu of a mark ▶.
    pub(super) fn debug_clicked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(clicked) = self.run.clicked.take() {
            let tests = clicked.target.test.into_iter().collect();
            self.debug_config(clicked.target.config, tests, window, cx);
        }
    }
}

/// What the variables of the call in front hold, at the lines that name them. None in a text that
/// isn't the one the program was built from.
fn values_in(
    editor: &Entity<Editor>,
    place: &Place,
    session: &Session,
    cx: &App,
) -> Vec<InlineValue> {
    let editor = editor.read(cx);
    let changed = editor.document().is_modified() || session.was_saved_since(&place.path);
    if changed || !crate::base::settings::editor(cx).debug_values {
        return Vec::new();
    }
    let mut local = false;
    let mut held = Vec::new();
    for row in session.variables() {
        if let Some(kind) = row.scope {
            let common = matches!(row.name.as_str(), "Global" | "Globals" | "globals");
            local = kind != ScopeKind::Registers && !common;
        }
        // The parts of a value aren't named in the code by themselves.
        let own = row.path.0.len() == 2;
        if let Some(variable) = row.variable.as_ref().filter(|_| local && own) {
            held.push(Held {
                name: &variable.name,
                value: &variable.value,
                kind: variable.type_name.as_deref(),
                changed: row.changed,
            });
        }
    }
    if held.is_empty() {
        return Vec::new();
    }
    let named = editor.named_variables(place.line);
    let values = inline_values(&named, &held).into_iter();
    values
        .map(|value| InlineValue {
            line: value.line,
            text: value.text.into(),
            changed: value.changed,
        })
        .collect()
}

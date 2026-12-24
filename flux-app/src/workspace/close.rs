use gpui::{App, AsyncWindowContext, Context, Entity, Task, WeakEntity, Window};

use super::enums::processes::Processes;
#[cfg(doc)]
use super::windows::confirm_processes;
use super::{
    CloseTab, CloseWindow, TabItem, Workspace, document_name, is_modified, last_window_quits,
    other_project_windows, start_quit,
};
use crate::base::dialog::Dialog;
use crate::base::icons::IconName;
use crate::editor::Editor;
use crate::editor::merge_view::MergeView;
use crate::frame::title_bar;
use crate::i18n::{tr, trf, trn};
use crate::terminal::TerminalGroup;

impl Workspace {
    // --- Closing ---

    pub(super) fn close_active_tab(
        &mut self,
        _: &CloseTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.active_item() {
            Some(item) => self.close_item(item, window, cx),
            // In an empty window, cmd-w closes the window itself.
            None => window.remove_window(),
        }
    }

    /// Closes a tab: a document as [`Self::close_tab`] does, a terminal tab after its terminals'
    /// running commands are confirmed.
    pub(super) fn close_item(
        &mut self,
        item: TabItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match item {
            TabItem::Editor(editor) => self.close_tab(editor, window, cx),
            TabItem::Terminal(group) => self.close_terminal_tab(group, window, cx),
            TabItem::Diff(view) => self.close_diff_tab(view, window, cx),
            TabItem::Merge(view) => self.close_merge_tab(view, window, cx),
            TabItem::Log(view) => {
                if let Some(index) = self.index_of_log(&view) {
                    self.remove_tab_at(index, window, cx);
                }
            }
            TabItem::Agent(chat) => self.close_claude_tab(chat, window, cx),
            TabItem::Image(view) => {
                if let Some(index) = self
                    .tabs
                    .iter()
                    .position(|tab| tab.item.image() == Some(&view))
                {
                    self.remove_tab_at(index, window, cx);
                }
            }
            TabItem::Plugin(key, _) => {
                if let Some(index) = self.index_of_plugin_tab(key) {
                    self.remove_tab_at(index, window, cx);
                }
            }
        }
    }

    /// Closes a terminal tab (× on the tab, ⌘W with focus outside its terminals); a running command
    /// is asked about first. Its terminals end with it.
    pub(super) fn close_terminal_tab(
        &mut self,
        group: Entity<TerminalGroup>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.closing {
            return;
        }
        let confirm = group.update(cx, |group, cx| group.confirm_close(window, cx));
        cx.spawn_in(window, async move |this, cx| {
            if confirm.await {
                this.update_in(cx, |this, window, cx| {
                    if let Some(index) = this.index_of_terminal(&group) {
                        this.remove_tab_at(index, window, cx);
                    }
                })
                .ok();
            }
        })
        .detach();
    }

    /// Closes a tab; a modified one only after the save prompt is answered.
    pub(super) fn close_tab(
        &mut self,
        editor: Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.closing {
            return;
        }
        if !is_modified(&editor, cx) {
            return self.remove_tab(&editor, window, cx);
        }
        let confirm = self.confirm(vec![editor.clone()], window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if confirm.await {
                this.update_in(cx, |this, window, cx| this.remove_tab(&editor, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    pub(super) fn close_window(
        &mut self,
        _: &CloseWindow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.request_close_window(window, cx) {
            window.remove_window();
        }
    }

    /// `true` means the window can be closed right away. Otherwise asks about the running commands
    /// and the unsaved documents and closes the window itself unless the user cancels.
    pub(super) fn request_close_window(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.closing {
            return false;
        }
        // Windows (part 10.9): an app ends with its last window — closing it (×, Alt+F4) quits
        // Flux the way Exit does: the same questions, the state saved for the next launch.
        if last_window_quits(title_bar::os()) && !other_project_windows(window, cx) {
            start_quit(cx);
            return false;
        }
        if self.running_processes(cx).is_empty()
            && self.claude.read(cx).working_sessions(cx).is_empty()
            && !self.tabs.iter().any(|tab| tab.item.is_modified(cx))
        {
            self.window_closing(window, cx);
            return true;
        }
        let confirm = self.confirm_close_all(Processes::CloseWindow, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if confirm.await {
                this.update_in(cx, |this, window, cx| this.window_closing(window, cx))
                    .ok();
                cx.update(|window, _| window.remove_window()).ok();
            }
        })
        .detach();
        false
    }

    /// Before the window closes or the app quits: one question about the commands running in the
    /// window's terminals (the panel's and the tabs'), then the unsaved documents, then
    /// the merge results not applied yet. `true` means everything may go.
    pub(super) fn confirm_close_all(
        &mut self,
        processes: Processes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        let documents = self.confirm_close_documents(processes, window, cx);
        let merges: Vec<Entity<MergeView>> = self
            .tabs
            .iter()
            .filter_map(|tab| tab.item.merge().cloned())
            .filter(|view| view.read(cx).is_modified(cx))
            .collect();
        if merges.is_empty() {
            return documents;
        }
        cx.spawn_in(window, async move |this, cx| {
            if !documents.await {
                return false;
            }
            for view in merges {
                let shown = this.update_in(cx, |this, window, cx| {
                    if let Some(index) = this
                        .tabs
                        .iter()
                        .position(|tab| tab.item.merge() == Some(&view))
                    {
                        this.activate(index, window, cx);
                    }
                    view.update(cx, |view, cx| view.confirm_close(window, cx))
                });
                let Ok(confirm) = shown else {
                    return false;
                };
                if !confirm.await {
                    return false;
                }
            }
            true
        })
    }

    /// The running commands and the unsaved documents of [`Self::confirm_close_all`]: with commands
    /// running in terminals or Claude at work, one short question first — all of them end with the
    /// window (a quit has asked once for every window: [`confirm_processes`]).
    fn confirm_close_documents(
        &mut self,
        processes: Processes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        if self.closing {
            return Task::ready(false);
        }
        let editors = self.editors(cx);
        let title = match processes {
            _ if !self.has_running_work(cx) => return self.confirm(editors, window, cx),
            Processes::Asked => return self.confirm(editors, window, cx),
            Processes::CloseWindow => tr("Close the window?"),
            Processes::CloseProject => tr("Close the project?"),
        };
        self.closing = true;
        window.activate_window();
        let answer = Dialog::warning(title)
            .message(tr("All running processes of this window will be stopped."))
            .danger(tr("Close"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            let terminate = answer.await == Some(0);
            this.update(cx, |this, _| this.closing = false).ok();
            if !terminate {
                return false;
            }
            let Ok(confirm) =
                this.update_in(cx, |this, window, cx| this.confirm(editors, window, cx))
            else {
                return false;
            };
            confirm.await
        })
    }

    /// Commands run in the window's terminals or Claude works in one of its sessions: closing the
    /// window or quitting asks first.
    pub(super) fn has_running_work(&self, cx: &App) -> bool {
        !self.running_processes(cx).is_empty()
            || !self.claude.read(cx).working_sessions(cx).is_empty()
    }

    /// Names of the commands running in the window's terminals: in the panel and in the tabs.
    pub(super) fn running_processes(&self, cx: &App) -> Vec<String> {
        self.terminal_groups(cx)
            .iter()
            .flat_map(|group| group.read(cx).running_processes(cx))
            .collect()
    }

    /// Asks about the modified documents in `editors`, one question for all. `true` means all are
    /// resolved (saved or discarded); `false` means canceled, a save error, or another review
    /// already in progress.
    pub(super) fn confirm(
        &mut self,
        editors: Vec<Entity<Editor>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        if self.closing {
            return Task::ready(false);
        }
        let modified: Vec<_> = editors.into_iter().filter(|e| is_modified(e, cx)).collect();
        if modified.is_empty() {
            return Task::ready(true);
        }
        self.closing = true;
        window.activate_window();
        cx.spawn_in(window, async move |this, cx| {
            let confirmed = ask_to_save(&this, modified, cx).await;
            this.update(cx, |this, _| this.closing = false).ok();
            confirmed
        })
    }
}

// --- Prompts about unsaved documents ---

/// One question about all the documents: "Save changes to “theme.rs”?", or "Save changes in
/// 3 files?" with their names. `true` means they were saved or allowed to be discarded; `false` —
/// canceled, or one of them could not be written.
pub(super) async fn ask_to_save(
    this: &WeakEntity<Workspace>,
    editors: Vec<Entity<Editor>>,
    cx: &mut AsyncWindowContext,
) -> bool {
    // By the time of the question a document may have been saved.
    let mut unsaved = Vec::new();
    for editor in editors {
        let name = editor.read_with(cx, |editor, _| {
            let document = editor.document();
            document.is_modified().then(|| document_name(document))
        });
        if let Ok(Some(name)) = name {
            unsaved.push((editor, name));
        }
    }
    let Some((first, _)) = unsaved.first() else {
        return true;
    };
    let shown = this.update_in(cx, |this, window, cx| {
        let active = this.active_editor();
        let in_sight = active.is_some_and(|active| unsaved.iter().any(|(it, _)| *it == active));
        if !in_sight {
            this.activate_editor(first, window, cx)
        }
    });
    if shown.is_err() {
        return false;
    }
    let names: Vec<&str> = unsaved.iter().map(|(_, name)| name.as_str()).collect();
    let (title, message) = save_question(&names);
    let answer = Dialog::info(title)
        .icon(IconName::File)
        .message(message)
        .primary(tr("Save"))
        .danger(tr("Don’t Save"))
        .cancel(tr("Cancel"))
        .show_async(cx)
        .await;
    match answer {
        Some(0) => save_all(unsaved.into_iter().map(|(editor, _)| editor), cx).await,
        Some(1) => true,
        _ => false,
    }
}

/// Saves the documents; a document with no path becomes "Save As". `false` — one of them is not on
/// disk: its tab stays.
async fn save_all(
    editors: impl Iterator<Item = Entity<Editor>>,
    cx: &mut AsyncWindowContext,
) -> bool {
    let mut saved = true;
    for editor in editors {
        saved &= match editor.update(cx, |editor, cx| editor.save(cx)) {
            Ok(saving) => saving.await,
            Err(_) => false,
        };
    }
    saved
}

/// How many names the question about several files has; the rest are counted.
const NAMED_FILES: usize = 6;

/// The title and the message of the question about the unsaved `names`.
fn save_question(names: &[&str]) -> (String, String) {
    let lost = tr("Your changes will be lost if you don’t save them.");
    if let [name] = names {
        return (trf("Save changes to “{0}”?", &[name]), lost.to_string());
    }
    let title = trn(
        names.len(),
        "Save changes in {n} file?",
        "Save changes in {n} files?",
    );
    let mut list = names[..names.len().min(NAMED_FILES)].join(", ");
    if names.len() > NAMED_FILES {
        let more = trf("and {0} more", &[&(names.len() - NAMED_FILES)]);
        list = format!("{list} {more}");
    }
    (title, format!("{list}. {lost}"))
}

#[cfg(test)]
mod tests {
    use super::save_question;

    #[test]
    fn several_files_are_asked_about_at_once_by_name() {
        let (title, message) = save_question(&["theme.rs"]);
        assert_eq!(title, "Save changes to “theme.rs”?");
        assert!(message.starts_with("Your changes"), "{message}");
        let (title, message) = save_question(&["a.rs", "b.rs", "c.rs"]);
        assert_eq!(title, "Save changes in 3 files?");
        assert!(message.starts_with("a.rs, b.rs, c.rs. Your"), "{message}");
        let (_, message) = save_question(&["a"; 9]);
        assert!(
            message.starts_with("a, a, a, a, a, a and 3 more. "),
            "{message}"
        );
    }
}

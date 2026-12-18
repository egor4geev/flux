use std::collections::HashMap;
use std::path::PathBuf;

use flux_search::match_list;
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, DismissEvent, MouseButton, SharedString, WeakEntity, Window, div, px,
};

use crate::base::components;
use crate::base::icons::{IconName, icon};
use crate::base::picker::{Picker, PickerDelegate, highlighted_text};
use crate::base::theme::{self, Theme};
use crate::i18n::{tr, trn};
use crate::project::model::task_contexts::{ContextList, Saved, load, now, remove, switch_to};
use crate::workspace::Workspace;

/// The popup's own key context: ⌘⌫ deletes the selected context (in the query field too).
const CONTEXT: &str = "Picker Contexts";

// --- The popup ---

impl ContextList {
    pub(in crate::project::model::task_contexts) fn new(
        workspace: WeakEntity<Workspace>,
        root: PathBuf,
        names: HashMap<String, String>,
    ) -> Self {
        let mut list = ContextList {
            contexts: load(&root),
            workspace,
            root,
            names,
            matches: Vec::new(),
            query: String::new(),
            now: now() as i64,
        };
        list.refilter();
        list
    }

    fn refilter(&mut self) {
        let titles: Vec<&str> = self
            .contexts
            .iter()
            .map(|saved| saved.title.as_str())
            .collect();
        self.matches = match_list(&self.query, &titles);
    }

    fn context(&self, index: usize) -> Option<&Saved> {
        self.contexts.get(self.matches.get(index)?.index)
    }

    /// What a row says under its title: how many tabs, whose, when.
    fn detail(&self, saved: &Saved) -> String {
        let tabs = saved.tabs.files.len() + saved.tabs.chats.len();
        let mut parts = vec![trn(tabs, "{n} tab", "{n} tabs")];
        if let Some(plugin) = &saved.plugin {
            parts.push(
                self.names
                    .get(plugin)
                    .cloned()
                    .unwrap_or_else(|| plugin.clone()),
            );
        }
        parts.push(crate::git::log::format_time(
            self.now,
            saved.saved_at as i64,
        ));
        parts.join(" · ")
    }
}

impl PickerDelegate for ContextList {
    fn placeholder(&self) -> SharedString {
        tr("Search contexts…").into()
    }

    fn match_count(&self) -> usize {
        self.matches.len()
    }

    fn update_matches(&mut self, query: &str, _: &mut Window, _: &mut Context<Picker<Self>>) {
        self.query = query.to_string();
        self.refilter();
    }

    fn confirm(&mut self, index: usize, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        let Some(saved) = self.context(index).cloned() else {
            return;
        };
        cx.emit(DismissEvent);
        self.workspace
            .update(cx, |workspace, cx| switch_to(workspace, &saved, window, cx))
            .ok();
    }

    fn render_match(
        &mut self,
        index: usize,
        selected: bool,
        _: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let (Some(found), Some(saved)) = (self.matches.get(index), self.context(index)) else {
            return div().into_any_element();
        };
        let name = if saved.plugin.is_some() {
            IconName::Checklist
        } else {
            IconName::Stash
        };
        // The trash shows on the row under the mouse and on the selected one: it fades in and out
        // with the row's hover (the button's id keeps the fade).
        let delete = components::icon_button(("context-delete", index), IconName::Trash, ui)
            .flex_none()
            .tooltip(components::tooltip(
                tr("Delete Context"),
                Some(
                    crate::base::keymap::shortcut("picker::DeleteSelected", "cmd-backspace").into(),
                ),
            ))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(
                cx.listener(move |picker, _, window, cx| picker.delegate.delete(index, window, cx)),
            )
            .when(!selected, |button| {
                button
                    .opacity(0.)
                    .group_hover("context-row", |style| style.opacity(1.))
            });
        div()
            .group("context-row")
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .child(icon(name, ui.dim).size(px(14.)).flex_none())
            .child(
                div()
                    .flex_shrink()
                    .min_w(px(96.))
                    .truncate()
                    .text_color(ui.foreground)
                    .child(highlighted_text(
                        saved.title.clone(),
                        &found.positions,
                        ui.match_text,
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.dim)
                    .child(self.detail(saved)),
            )
            .child(delete)
            .into_any_element()
    }

    fn empty_message(&self) -> SharedString {
        if self.contexts.is_empty() {
            tr("No saved contexts in this project").into()
        } else {
            tr("No matches").into()
        }
    }

    fn confirm_label(&self) -> &'static str {
        tr("load")
    }

    fn key_context(&self) -> &'static str {
        CONTEXT
    }

    fn delete_label(&self) -> Option<&'static str> {
        Some(tr("delete"))
    }

    fn delete(&mut self, index: usize, _: &mut Window, cx: &mut Context<Picker<Self>>) {
        let Some(saved) = self.context(index).cloned() else {
            return;
        };
        remove(&self.root, &saved.key);
        self.contexts.retain(|known| known.key != saved.key);
        self.refilter();
        cx.notify();
    }
}

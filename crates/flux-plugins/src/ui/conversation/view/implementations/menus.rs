use std::path::PathBuf;

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{MessagePart, RowAction};
use gpui::prelude::*;
use gpui::{App, ClipboardItem, Context, DismissEvent, Entity, Focusable, Pixels, Point, Window};

use crate::actions::{ChooseAction, CopyText, OpenPart, RevealPart, SavePartAs, SelectMessage};
use crate::base::context_menu::ContextMenu;
use crate::base::icons::IconName;
use crate::i18n::tr;
use crate::model::conversation::view::{is_web_link, message_text, offers};
use crate::services::conversation::view::{copy_part, dirs_downloads, part_path};
use crate::ui::conversation::selecting;
use crate::ui::conversation::view::{Conversation, Menu, open_with_system, reveal_path};

impl Conversation {
    // --- Clicks ---

    pub(in crate::ui::conversation::view) fn click_quote(
        &mut self,
        message: &str,
        quoted: &str,
        cx: &mut Context<Self>,
    ) {
        if self.messages.contains_key(quoted) {
            self.reveal(quoted);
            cx.notify();
        } else {
            self.emit(
                UiEvent::QuoteClicked((message.to_string(), quoted.to_string())),
                cx,
            );
        }
    }

    /// A link of a message (its text, its preview): a web one opens in the browser — unless the
    /// plugin opens every link (`own-links`) —, any other goes to the plugin.
    pub(in crate::ui::conversation::view) fn click_link(
        &mut self,
        message: &str,
        link: &str,
        cx: &mut Context<Self>,
    ) {
        if is_web_link(link) && !self.spec.own_links {
            crate::base::links::open_url(link, cx);
        } else {
            self.emit(
                UiEvent::LinkClicked((message.to_string(), link.to_string())),
                cx,
            );
        }
    }

    /// A picture's file the plugin may show.
    pub(in crate::ui::conversation) fn allowed_path(
        &self,
        path: Option<&String>,
        cx: &mut App,
    ) -> Option<PathBuf> {
        let path = PathBuf::from(path?);
        crate::images::allowed(&self.plugin, &path, cx).then_some(path)
    }

    pub(in crate::ui::conversation::view) fn click_file(
        &mut self,
        message: &str,
        part: usize,
        cx: &mut Context<Self>,
    ) {
        match self.part_path(message, part) {
            Some(path) => open_with_system(&path, cx),
            None => self.emit(UiEvent::PartClicked((message.to_string(), part as u32)), cx),
        }
    }

    /// The file of a downloaded picture or file part.
    pub(in crate::ui::conversation::view) fn part_path(
        &self,
        message: &str,
        part: usize,
    ) -> Option<PathBuf> {
        part_path(&self.messages, message, part)
    }

    // --- The menu ---

    pub(in crate::ui::conversation) fn open_menu(
        &mut self,
        message: String,
        part: Option<usize>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(found) = self.messages.get(&message) else {
            return;
        };
        let text = message_text(found);
        // A selection in this message: Copy Text copies it, an action quotes it.
        let quote = self.selected_quote(&message);
        let selected = self.selected_text(&message);
        // An advertisement's picture (part 5) isn't the user's to open or keep.
        let part = part
            .filter(|part| self.part_path(&message, *part).is_some())
            .or_else(|| {
                (0..found.parts.len()).find(|part| self.part_path(&message, *part).is_some())
            })
            .filter(|_| found.sponsored.is_none());
        // What takes the message away stands last, in red, apart from the rest.
        let (removing, actions): (Vec<RowAction>, Vec<RowAction>) = self
            .spec
            .message_actions
            .iter()
            .filter(|action| offers(found, action))
            .cloned()
            .partition(|action| menu_icon(action) == Some(IconName::Trash));
        let selectable = !self.spec.selection_actions.is_empty() && selecting::selectable(found);
        window.focus(&self.focus_handle);
        let menu = cx.new(|cx| {
            let choose = |menu: ContextMenu, action: &RowAction| {
                let menu = menu.entry(
                    action.label.clone().unwrap_or_else(|| action.id.clone()),
                    ChooseAction {
                        message: message.clone(),
                        action: action.id.clone(),
                        quote: quote.clone(),
                    },
                );
                match menu_icon(action) {
                    Some(name) => menu.icon(name),
                    None => menu,
                }
            };
            let mut menu = actions.iter().fold(ContextMenu::new(window, cx), choose);
            let copy = if selected.is_some() {
                tr("Copy Selected Text")
            } else {
                tr("Copy Text")
            };
            menu = menu.separator().entry_if(
                !text.is_empty(),
                copy,
                CopyText {
                    message: message.clone(),
                    selected,
                },
            );
            if !text.is_empty() {
                menu = menu.icon(IconName::Copy);
            }
            // Selecting messages (part 5), where the plugin has actions for them.
            if selectable {
                let message = message.clone();
                menu = menu
                    .entry(tr("Select"), SelectMessage { message })
                    .icon(IconName::CheckCircle);
            }
            if let Some(part) = part {
                menu = file_entries(menu.separator(), &message, part);
            }
            removing.iter().fold(menu.separator(), |menu, action| {
                choose(menu, action).danger()
            })
        });
        self.show_menu(menu, position, window, cx);
    }

    /// Shows a menu at `position`, with the keyboard (taken from whoever has it now, and given
    /// back when the menu closes with it); it closes as menus do.
    pub(in crate::ui::conversation::view) fn show_menu(
        &mut self,
        menu: Entity<ContextMenu>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let return_focus = window
            .focused(cx)
            .unwrap_or_else(|| self.focus_handle.clone());
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(Menu {
            menu,
            position,
            return_focus,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    /// The menu closed: the keyboard goes back where it was if the menu still had it (Esc; a
    /// chosen item has given it back already, a click elsewhere took it).
    pub(in crate::ui::conversation::view) fn close_menu(
        &mut self,
        menu: &Entity<ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        if let Some(open) = self.menu.take()
            && had_focus
        {
            window.focus(&open.return_focus);
        }
        cx.notify();
    }

    pub(in crate::ui::conversation::view) fn choose_action(
        &mut self,
        action: &ChooseAction,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.choose(&action.message, &action.action, action.quote.clone(), cx);
    }

    /// A message's action: with the selected part of its text, a quoted one (API 0.5) — the
    /// selection has served then and goes.
    pub(in crate::ui::conversation::view) fn choose(
        &mut self,
        message: &str,
        action: &str,
        quote: Option<(String, u32)>,
        cx: &mut Context<Self>,
    ) {
        let (message, action) = (message.to_string(), action.to_string());
        match quote {
            Some((text, offset)) => {
                self.selection = None;
                cx.notify();
                self.emit(
                    UiEvent::MessageActionQuoted((message, action, text, offset)),
                    cx,
                )
            }
            None => self.emit(UiEvent::MessageAction((message, action)), cx),
        }
    }

    pub(in crate::ui::conversation::view) fn select_message(
        &mut self,
        action: &SelectMessage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_selecting(&action.message, window, cx);
    }

    pub(in crate::ui::conversation::view) fn copy_text(
        &mut self,
        action: &CopyText,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = match &action.selected {
            Some(selected) => Some(selected.clone()),
            None => self.messages.get(&action.message).map(message_text),
        };
        if let Some(text) = text {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    pub(in crate::ui::conversation::view) fn open_part(
        &mut self,
        action: &OpenPart,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(path) = self.part_path(&action.message, action.part) {
            open_with_system(&path, cx);
        }
    }

    pub(in crate::ui::conversation::view) fn reveal_part(
        &mut self,
        action: &RevealPart,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(path) = self.part_path(&action.message, action.part) {
            reveal_path(&path, cx);
        }
    }

    pub(in crate::ui::conversation::view) fn save_part_as(
        &mut self,
        action: &SavePartAs,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(source) = self.part_path(&action.message, action.part) else {
            return;
        };
        let name = match self.messages[&action.message].parts.get(action.part) {
            Some(MessagePart::File(file)) => file.name.clone(),
            _ => source
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        let directory = dirs_downloads();
        let target = cx.prompt_for_new_path(&directory, Some(&name));
        cx.spawn_in(window, async move |_, cx| {
            if let Ok(Ok(Some(target))) = target.await {
                let copied = cx
                    .background_executor()
                    .spawn(async move { copy_part(&source, &target) })
                    .await;
                if let Err(error) = copied {
                    log::warn!("couldn't save a conversation's file: {error}");
                }
            }
        })
        .detach();
    }
}

/// The icon of a message's action in its menu: one of Flux's own.
fn menu_icon(action: &RowAction) -> Option<IconName> {
    action.icon.as_deref().and_then(IconName::from_file_name)
}

/// What a downloaded picture or file of a message offers.
fn file_entries(menu: ContextMenu, message: &str, part: usize) -> ContextMenu {
    let message = message.to_string();
    let reveal = match cfg!(target_os = "windows") {
        true => tr("Show in Explorer"),
        false => tr("Show in Finder"),
    };
    let (open, show) = (message.clone(), message.clone());
    menu.entry(
        tr("Open"),
        OpenPart {
            message: open,
            part,
        },
    )
    .icon(IconName::ArrowUpRight)
    .entry(
        reveal,
        RevealPart {
            message: show,
            part,
        },
    )
    .icon(IconName::FolderOpen)
    .entry(tr("Save As…"), SavePartAs { message, part })
    .icon(IconName::Download)
}

use std::path::PathBuf;

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::Composed;
use gpui::prelude::*;
use gpui::{Context, Entity, Focusable, Pixels, Point, Window, px};

use crate::actions::SendWith;
use crate::base::context_menu::ContextMenu;
use crate::base::prompt_input::{PromptInput, PromptInputEvent};
use crate::i18n::tr;
use crate::model::conversation::view::{Mark, format_marks};
use crate::services::conversation::view::{can_attach, save_pasted};
use crate::ui::conversation::view::{
    CancelEdit, Conversation, DRAFT_DELAY, FormatBold, FormatItalic, FormatLink, FormatMonospace,
    FormatSpoiler, FormatStrikethrough, Send, ShowFieldMenu, link_dialog,
};

impl Conversation {
    // --- The field ---

    pub(in crate::ui::conversation::view) fn on_input(
        &mut self,
        _: Entity<PromptInput>,
        event: &PromptInputEvent,
        cx: &mut Context<Self>,
    ) {
        // The word at the caret may ask for suggestions (part 5).
        if matches!(
            event,
            PromptInputEvent::Changed | PromptInputEvent::SelectionChanged
        ) {
            self.update_suggestions(cx);
        }
        match event {
            PromptInputEvent::Changed => {
                let text = self.input.read(cx).text();
                // An edited message's text isn't the new message's draft.
                if self.editing.is_some() || self.plugin_draft.as_deref() == Some(text.as_str()) {
                    return;
                }
                self.plugin_draft = None;
                self.draft_timer = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(DRAFT_DELAY).await;
                    this.update(cx, |this, cx| {
                        let text = this.input.read(cx).text();
                        this.emit(UiEvent::DraftChanged(text), cx);
                    })
                    .ok();
                }));
            }
            PromptInputEvent::ImagePasted(image) if self.takes_files() => {
                let image = image.clone();
                let saved = cx
                    .background_executor()
                    .spawn(async move { save_pasted(&image) });
                cx.spawn(async move |this, cx| {
                    if let Some(path) = saved.await {
                        this.update(cx, |this, cx| this.attach(vec![path], cx)).ok();
                    }
                })
                .detach();
            }
            PromptInputEvent::FilesPasted(paths) if self.takes_files() => {
                self.attach(paths.clone(), cx)
            }
            // ↑ in the empty field, as in the messengers: the plugin may answer with the user's
            // last message to edit.
            PromptInputEvent::UpWhenEmpty if self.editing.is_none() => {
                self.emit(UiEvent::EditLast, cx)
            }
            _ => {}
        }
    }

    /// The field takes files: its spec says so, and it isn't editing a message.
    pub(in crate::ui::conversation::view) fn takes_files(&self) -> bool {
        self.editing.is_none()
            && self
                .spec
                .composer
                .as_ref()
                .is_some_and(|composer| composer.attachments)
    }

    /// Files handed to the conversation: chips in the field, and pictures the plugin may show —
    /// the message it sends with them shows the photo from wherever it was.
    pub(in crate::ui::conversation::view) fn attach(
        &mut self,
        paths: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        for path in paths {
            if can_attach(&path, &self.attachments) {
                crate::images::grant(&self.plugin, &path, cx);
                self.attachments.push(path);
            }
        }
        cx.notify();
    }

    /// Leaves the editing of a message: the bar goes, the field is emptied (not echoed as a
    /// draft).
    pub(in crate::ui::conversation::view) fn leave_editing(&mut self, cx: &mut Context<Self>) {
        self.editing = None;
        self.draft_timer = None;
        self.plugin_draft = Some(String::new());
        self.input.update(cx, |input, cx| input.set_text("", cx));
        cx.notify();
    }

    /// Esc in the field: leaves the editing (`edit-cancelled`); otherwise Esc does what it does
    /// around the field.
    pub(in crate::ui::conversation::view) fn cancel_edit(
        &mut self,
        _: &CancelEdit,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing.is_none() {
            cx.propagate();
            return;
        }
        self.leave_editing(cx);
        self.emit(UiEvent::EditCancelled, cx);
    }

    pub(in crate::ui::conversation::view) fn choose_files(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(tr("Attach").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                this.update(cx, |this, cx| this.attach(paths, cx)).ok();
            }
        })
        .detach();
    }

    /// What is in the field now.
    pub(in crate::ui::conversation::view) fn composed(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Composed {
        Composed {
            text: self.input.update(cx, |input, _| input.text_to_send()),
            files: self
                .attachments
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect(),
            reply_to: self
                .reply_to
                .as_ref()
                .and_then(|quote| quote.message.clone()),
        }
    }

    pub(in crate::ui::conversation::view) fn send(
        &mut self,
        _: &Send,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Editing: the message's new text goes out, and the field is back to a new message.
        if let Some(edit) = self.editing.clone() {
            let text = self.input.update(cx, |input, _| input.text_to_send());
            self.leave_editing(cx);
            self.emit(UiEvent::Edited((edit.message, text)), cx);
            return;
        }
        self.send_composed(None, cx);
    }

    /// One of the field's other ways to send (part 5): as ↵, the option's id with it.
    pub(in crate::ui::conversation::view) fn send_with(
        &mut self,
        action: &SendWith,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing.is_none() {
            self.send_composed(Some(action.option.clone()), cx);
        }
    }

    /// The field goes out — `composed`, or `composed-with` the option — and is empty again.
    pub(in crate::ui::conversation::view) fn send_composed(
        &mut self,
        option: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let composed = self.composed(cx);
        // Messages to forward go with an empty field too (part 5).
        if composed.text.trim().is_empty() && composed.files.is_empty() && self.forwarding.is_none()
        {
            return;
        }
        self.emit(
            match option {
                Some(option) => UiEvent::ComposedWith((option, composed)),
                None => UiEvent::Composed(composed),
            },
            cx,
        );
        self.attachments.clear();
        self.reply_to = None;
        self.forwarding = None;
        self.draft_timer = None;
        self.plugin_draft = Some(String::new());
        self.input.update(cx, |input, cx| input.set_text("", cx));
        self.scroll_to_bottom(cx);
    }

    // --- The field's formatting (API 0.5) ---

    pub(in crate::ui::conversation::view) fn formatting(&self) -> bool {
        self.spec
            .composer
            .as_ref()
            .is_some_and(|composer| composer.formatting)
    }

    /// Puts `mark` around the field's selection (takes it away when it is there), or passes the
    /// key on when the field has no formatting.
    pub(in crate::ui::conversation::view) fn format(&mut self, mark: Mark, cx: &mut Context<Self>) {
        if !self.formatting() {
            return cx.propagate();
        }
        self.input.update(cx, |input, cx| {
            let edit = format_marks(&input.text(), input.selected_range(), mark);
            input.replace_selecting(edit.range, &edit.text, edit.selected, cx);
        });
    }

    /// ⌘K: asks the link's address, then the selection (or the address itself) becomes
    /// `[text](address)`.
    pub(in crate::ui::conversation::view) fn format_link(
        &mut self,
        _: &FormatLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.formatting() {
            return cx.propagate();
        }
        let selected = self.input.read(cx).selected_range();
        let input = self.input.downgrade();
        (cx.global::<crate::PluginHost>().toggle_input)(
            Box::new(move |window, cx| link_dialog(input, selected, window, cx)),
            window,
            cx,
        );
    }

    /// ⇧F10 in the field: its menu at the field's corner.
    pub(in crate::ui::conversation::view) fn show_field_menu(
        &mut self,
        _: &ShowFieldMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let position = match self.field_bounds.get() {
            Some(bounds) => bounds.origin + gpui::point(px(16.), px(12.)),
            None => window.mouse_position(),
        };
        self.open_field_menu(position, window, cx);
    }

    /// The field's menu: Cut, Copy, Paste, Select All, and Formatting when the field has it.
    pub(in crate::ui::conversation::view) fn open_field_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The menu's actions go to the field.
        window.focus(&self.input.focus_handle(cx));
        let selected = self.input.read(cx).has_selection();
        let formatting = self.formatting();
        let menu = cx.new(|cx| {
            let menu = ContextMenu::new(window, cx)
                .entry_if(selected, tr("Cut"), crate::base::prompt_input::Cut)
                .entry_if(selected, tr("Copy"), crate::base::prompt_input::Copy)
                .entry(tr("Paste"), crate::base::prompt_input::Paste)
                .entry(tr("Select All"), crate::base::prompt_input::SelectAll);
            if !formatting {
                return menu;
            }
            menu.separator().submenu(tr("Formatting"), |submenu| {
                submenu
                    .entry(tr("Bold"), FormatBold)
                    .entry(tr("Italic"), FormatItalic)
                    .entry(tr("Strikethrough"), FormatStrikethrough)
                    .entry(tr("Spoiler"), FormatSpoiler)
                    .entry(tr("Monospace"), FormatMonospace)
                    .separator()
                    .entry(tr("Link…"), FormatLink)
            })
        });
        self.show_menu(menu, position, window, cx);
    }

    /// The Send button's menu (part 5): the field's other ways to send; none while it edits.
    pub(in crate::ui::conversation::view) fn open_send_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The keyboard stays with the field, with a menu or without one.
        window.focus(&self.input.focus_handle(cx));
        let options = match &self.spec.composer {
            Some(composer) if self.editing.is_none() && !composer.send_options.is_empty() => {
                composer.send_options.clone()
            }
            _ => return,
        };
        let count = options.len();
        let menu = cx.new(|cx| {
            options
                .iter()
                .fold(ContextMenu::new(window, cx), |menu, option| {
                    menu.entry(
                        option.label.clone().unwrap_or_else(|| option.id.clone()),
                        SendWith {
                            option: option.id.clone(),
                        },
                    )
                })
        });
        // Above Send, its right edge at the button's (part 5), as a button's menu; at the click
        // before the button is drawn.
        let position = self.send_bounds.get().map_or(position, |send| {
            gpui::point(
                send.right() - px(crate::base::context_menu::MENU_MIN_WIDTH),
                send.top() - px(crate::base::popup::POPUP_GAP + ContextMenu::height_of(count)),
            )
        });
        self.show_menu(menu, position, window, cx);
    }
}

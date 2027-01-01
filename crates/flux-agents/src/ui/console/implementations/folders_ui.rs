use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, Focusable, FontWeight, MouseButton, MouseDownEvent,
    SharedString, Stateful, Window, div, px,
};

use crate::api::AgentConsoleEvent;
use crate::model::console::{ConsoleRowKind, ProjectedRow, RowId, RowKey, Section};
use crate::ui::console::implementations::agent_console::{GROUP_BORDER, ROW_PADDING};
use crate::ui::console::implementations::session_rows::{more_button, small_button};
use crate::ui::console::{
    AgentConsole, CancelFolderEdit, ConfirmFolderEdit, DeleteSelectedFolder, DraggedConsoleSession,
    EDIT_CONTEXT, FolderEdit, FolderEditKind, MoveToFolder, NewSessionInSelectedFolder,
    aggregate_badges, row_element_id, under,
};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, chevron, icon};
use flux_base::input::TextInput;
use flux_base::theme::{self, Theme, UiColors};

/// The hover group of a folder's line: its "+" shows under the pointer.
const FOLDER_GROUP: &str = "claude-console-folder";

impl AgentConsole {
    pub(in crate::ui::console) fn start_new_folder(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.scroll.set_offset(gpui::Point::default());
        self.start_folder_edit(FolderEditKind::New, "", window, cx);
    }

    pub(in crate::ui::console) fn start_rename_folder(
        &mut self,
        folder_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = self
            .store
            .read(cx)
            .folder(&folder_id)
            .map(|f| f.name.clone())
        else {
            return;
        };
        self.start_folder_edit(FolderEditKind::Rename(folder_id), &name, window, cx);
    }

    fn start_folder_edit(
        &mut self,
        kind: FolderEditKind,
        initial: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            let mut field = TextInput::new(tr("Folder name"), cx).compact();
            if !initial.is_empty() {
                field.set_text(initial, cx);
                field.select_all(cx);
            }
            field
        });
        let focus = input.focus_handle(cx);
        let focus_sub = cx.on_focus_out(&focus, window, |this, _, window, cx| {
            this.cancel_folder_edit(false, window, cx);
        });
        window.focus(&focus);
        self.folder_edit = Some(FolderEdit {
            kind,
            input,
            _focus_sub: focus_sub,
        });
        cx.notify();
    }

    pub(in crate::ui::console) fn confirm_folder_edit(
        &mut self,
        _: &ConfirmFolderEdit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(edit) = self.folder_edit.take() else {
            return;
        };
        let name = edit.input.read(cx).text().trim().to_string();
        if !name.is_empty() {
            match edit.kind {
                FolderEditKind::New => {
                    let created = self
                        .store
                        .update(cx, |store, cx| store.create_folder(name, cx));
                    if let Some(folder) = created {
                        self.selected = Some(RowKey {
                            section: Section::Folders,
                            id: RowId::Folder(folder.id),
                        });
                    }
                }
                FolderEditKind::Rename(folder_id) => {
                    self.store.update(cx, |store, cx| {
                        store.rename_folder(&folder_id, name, cx);
                    });
                    self.selected = Some(RowKey {
                        section: Section::Folders,
                        id: RowId::Folder(folder_id),
                    });
                }
            }
        }
        window.focus(&self.focus_handle);
        cx.notify();
    }

    pub(in crate::ui::console) fn cancel_folder_edit(
        &mut self,
        refocus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.folder_edit.take().is_none() {
            return;
        }
        if refocus {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }

    pub(in crate::ui::console) fn cancel_folder_edit_action(
        &mut self,
        _: &CancelFolderEdit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cancel_folder_edit(true, window, cx);
    }

    pub(in crate::ui::console) fn new_session_in_selected_folder(
        &mut self,
        _: &NewSessionInSelectedFolder,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(RowKey {
            section: Section::Folders,
            id: RowId::Folder(folder_id),
        }) = self.selected.clone()
        else {
            return;
        };
        self.store.update(cx, |store, cx| {
            store.set_folder_collapsed(&folder_id, false, cx);
        });
        cx.emit(AgentConsoleEvent::NewSessionInFolder(folder_id));
    }

    pub(in crate::ui::console) fn delete_selected_folder(
        &mut self,
        _: &DeleteSelectedFolder,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        let RowId::Folder(folder_id) = row.key.id.clone() else {
            return;
        };
        self.select_past(&row, cx);
        self.folder_history_open.remove(&folder_id);
        self.store
            .update(cx, |store, cx| store.delete_folder(&folder_id, cx));
    }

    pub(in crate::ui::console) fn move_selected_to_folder(
        &mut self,
        action: &MoveToFolder,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        if !matches!(row.kind, ConsoleRowKind::Session { .. }) {
            return;
        }
        let Some(item) = row.item else {
            return;
        };
        let target_folder = action.0.clone();
        self.store.update(cx, |store, cx| {
            store.move_session_to_folder(&item, target_folder.as_deref(), cx);
        });
    }

    /// Inline row rendered at the top of the folder list while creating a new folder.
    pub(in crate::ui::console) fn render_new_folder_row(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let edit = self.folder_edit.as_ref()?;
        if edit.kind != FolderEditKind::New {
            return None;
        }
        let ui = Theme::ui(cx);
        Some(
            div()
                .id("claude-console-new-folder-row")
                .key_context(EDIT_CONTEXT)
                .on_action(cx.listener(Self::confirm_folder_edit))
                .on_action(cx.listener(Self::cancel_folder_edit_action))
                .my(px(2.))
                .px(px(ROW_PADDING))
                .h(px(ui::metrics(cx).row))
                .flex()
                .items_center()
                .gap_1p5()
                .child(icon(IconName::FolderPlus, ui.accent).size(px(14.)))
                .child(div().flex_1().min_w_0().child(edit.input.clone()))
                .into_any_element(),
        )
    }

    /// Renders each folder (header, active chats, level-2 subagents, `History (N)`, and expanded
    /// history rows) inside one contiguous drop-target container so dragging a session anywhere
    /// over a folder's area moves it into that folder.
    pub(in crate::ui::console) fn render_folder_groups(
        &mut self,
        rows: &[ProjectedRow],
        focused: bool,
        now: i64,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let mut groups: Vec<(String, Vec<(usize, &ProjectedRow)>)> = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            if !matches!(row.key.section, Section::Folders | Section::FolderHistory) {
                continue;
            }
            if let ConsoleRowKind::Folder { folder_id, .. } = &row.kind {
                groups.push((folder_id.clone(), vec![(index, row)]));
            } else if let Some((_, items)) = groups.last_mut() {
                items.push((index, row));
            }
        }
        if groups.is_empty() {
            return None;
        }
        let ui = Theme::ui(cx);
        let mut container = div().flex().flex_col();
        for (position, (folder_id, items)) in groups.into_iter().enumerate() {
            let over_fid = folder_id.clone();
            let drop_fid = folder_id.clone();
            let started = items.len() > 1;
            let collapsed = matches!(
                items[0].1.kind,
                ConsoleRowKind::Folder {
                    collapsed: true,
                    ..
                }
            );
            let mut group = group_box()
                .id(SharedString::from(format!(
                    "claude-console-folder-group-{folder_id}"
                )))
                .drag_over::<DraggedConsoleSession>(move |style, dragged, _, _| {
                    if dragged.source_folder_id.as_deref() == Some(over_fid.as_str()) {
                        style
                    } else {
                        style
                            .bg(ui.drop_target)
                            .border_color(UiColors::tint(ui.accent, 0.5))
                    }
                })
                .on_drop(
                    cx.listener(move |this, dragged: &DraggedConsoleSession, _, cx| {
                        if dragged.source_folder_id.as_deref() != Some(drop_fid.as_str()) {
                            this.store.update(cx, |store, cx| {
                                store.move_session_to_folder(&dragged.target, Some(&drop_fid), cx);
                            });
                        }
                    }),
                );
            for (index, row) in items {
                group =
                    group.child(self.render_projected_row(index, row, focused, now, window, cx));
            }
            if !started && !collapsed && self.known_empty(cx) {
                group = group.child(self.render_start_chat(&folder_id, ui, cx));
            }
            container = container
                .when(position > 0, |list| list.child(group_line(ui)))
                .child(group);
        }
        Some(container.into_any_element())
    }

    /// An open folder with nothing in it.
    fn render_start_chat(
        &self,
        folder_id: &str,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = folder_id.to_string();
        quiet_line(
            SharedString::from(format!("claude-console-start-{folder_id}")),
            tr("Start a Chat"),
            ui,
        )
        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
            cx.emit(AgentConsoleEvent::NewSessionInFolder(id.clone()))
        }))
    }

    fn render_folder_rename_row(
        &self,
        key: &RowKey,
        collapsed: bool,
        folder_icon: IconName,
        input: gpui::Entity<TextInput>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id(row_element_id(key))
            .key_context(EDIT_CONTEXT)
            .on_action(cx.listener(Self::confirm_folder_edit))
            .on_action(cx.listener(Self::cancel_folder_edit_action))
            .px(px(ROW_PADDING - 2.))
            .h(px(ui::metrics(cx).row))
            .flex()
            .items_center()
            .gap_1p5()
            .child(chevron(if collapsed { 0. } else { 1. }, ui.text_muted).size(px(12.)))
            .child(icon(folder_icon, ui.accent).size(px(15.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(input),
            )
            .into_any_element()
    }

    /// Renders a level-1 user folder row with collapse chevron, count, bubbled badges when
    /// collapsed, inline rename field, context menu, and session drop target.
    pub(in crate::ui::console) fn render_folder_row(
        &self,
        row: &ProjectedRow,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ConsoleRowKind::Folder {
            folder_id,
            name,
            collapsed,
            aggregate,
        } = &row.kind
        else {
            return div().into_any_element();
        };
        let ui = Theme::ui(cx);
        let folder_icon = if *collapsed {
            IconName::Folder
        } else {
            IconName::FolderOpen
        };
        if let Some(input) = self.folder_edit.as_ref().and_then(|edit| match &edit.kind {
            FolderEditKind::Rename(id) if id == folder_id => Some(edit.input.clone()),
            _ => None,
        }) {
            return self.render_folder_rename_row(&row.key, *collapsed, folder_icon, input, ui, cx);
        }
        let badges = (*collapsed)
            .then(|| aggregate_badges(aggregate, "folder", folder_id, ui))
            .flatten();
        let click_fid = folder_id.clone();
        let (right_key, more_key) = (row.key.clone(), row.key.clone());
        let new_in = folder_id.clone();
        let element = |part: &str| SharedString::from(format!("claude-folder-{part}-{folder_id}"));
        self.highlighted(&row.key, focused, ui, cx)
            .group(FOLDER_GROUP)
            .flex()
            .items_center()
            .gap_1p5()
            .px(px(ROW_PADDING - 2.))
            .h(px(ui::metrics(cx).row))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.store.update(cx, |store, cx| {
                    store.toggle_folder_collapsed(&click_fid, cx)
                });
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.selected = Some(right_key.clone());
                    this.open_folder_menu(event.position, window, cx);
                }),
            )
            .child(chevron(if *collapsed { 0. } else { 1. }, ui.text_muted).size(px(12.)))
            .child(icon(folder_icon, ui.accent).size(px(15.)))
            .child(group_name(name.clone(), aggregate.active_count, ui))
            .children(badges)
            .child(
                small_button(element("new"), IconName::Plus, ui)
                    .opacity(0.)
                    .group_hover(FOLDER_GROUP, |style| style.opacity(1.))
                    .tooltip(ui::tooltip(tr("New Session in Folder"), None))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.store.update(cx, |store, cx| {
                            store.set_folder_collapsed(&new_in, false, cx)
                        });
                        cx.emit(AgentConsoleEvent::NewSessionInFolder(new_in.clone()))
                    })),
            )
            .child(
                more_button(element("more"), ui)
                    .tooltip(ui::tooltip(tr("Folder Actions"), None))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.selected = Some(more_key.clone());
                            this.open_folder_menu(under(event.position), window, cx);
                        }),
                    )
                    .on_click(|_, _, cx| cx.stop_propagation()),
            )
            .into_any_element()
    }

    /// "History (N)" at the end of a folder or of "Now".
    pub(in crate::ui::console) fn render_folder_history_row(
        &self,
        row: &ProjectedRow,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ConsoleRowKind::FolderHistory {
            folder_id,
            count,
            open,
            aggregate,
        } = &row.kind
        else {
            return div().into_any_element();
        };
        let ui = Theme::ui(cx);
        let badges = (!*open)
            .then(|| aggregate_badges(aggregate, "fhist", folder_id, ui))
            .flatten();
        let toggle_fid = folder_id.clone();
        self.highlighted(&row.key, focused, ui, cx)
            .flex()
            .items_center()
            .gap_1p5()
            .ml(px(12.))
            .px(px(ROW_PADDING))
            .h(px(ui::metrics(cx).row - 3.))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if !this.folder_history_open.remove(&toggle_fid) {
                    this.folder_history_open.insert(toggle_fid.clone());
                }
                cx.notify();
            }))
            .child(chevron(if *open { 1. } else { 0. }, ui.text_muted).size(px(11.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(trf("History ({0})", &[count])),
            )
            .children(badges)
            .into_any_element()
    }

    /// Invisible trailing drop target at the bottom of the list so dragging a foldered session
    /// into empty space always removes it from its folder.
    pub(in crate::ui::console) fn render_root_tail_drop_zone(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        div()
            .id("claude-console-root-tail-drop")
            .flex_1()
            .min_h(px(28.))
            .mt(px(4.))
            .rounded(px(RADIUS_SM))
            .drag_over::<DraggedConsoleSession>(move |style, dragged, _, _| {
                if dragged.source_folder_id.is_some() {
                    style
                        .bg(ui.drop_target)
                        .border_1()
                        .border_color(UiColors::tint(ui.accent, 0.5))
                } else {
                    style
                }
            })
            .on_drop(cx.listener(|this, dragged: &DraggedConsoleSession, _, cx| {
                if dragged.source_folder_id.is_some() {
                    this.store.update(cx, |store, cx| {
                        store.move_session_to_folder(&dragged.target, None, cx);
                    });
                }
            }))
            .into_any_element()
    }
}

/// The box of a folder or of "Now": sessions dragged over it light it up.
pub(in crate::ui::console) fn group_box() -> Div {
    div()
        .flex_none()
        .rounded(px(RADIUS_SM))
        .border(px(GROUP_BORDER))
        .border_color(gpui::transparent_black())
        .flex()
        .flex_col()
        .gap(px(2.))
}

/// The line between the groups of the list.
pub(in crate::ui::console) fn group_line(ui: UiColors) -> Div {
    ui::divider(ui).my(px(5.))
}

/// A group's name and how many sessions are active in it.
pub(in crate::ui::console) fn group_name(
    name: impl Into<SharedString>,
    count: usize,
    ui: UiColors,
) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(7.))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_MD))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.foreground)
                .child(name.into()),
        )
        .when(count > 0, |line| {
            line.child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(count.to_string()),
            )
        })
}

/// What to do in an empty group, under its name.
pub(in crate::ui::console) fn quiet_line(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .ml(px(12.))
        .px(px(ROW_PADDING))
        .h(px(26.))
        .flex()
        .items_center()
        .rounded(px(RADIUS_SM))
        .cursor_pointer()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        .child(label)
}

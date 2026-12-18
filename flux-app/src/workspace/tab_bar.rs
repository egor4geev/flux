use std::path::{Path, PathBuf};

use gpui::{
    App, Bounds, Context, DragMoveEvent, Entity, EntityId, MouseButton, MouseDownEvent,
    MouseUpEvent, Pixels, Point, Render, SharedString, Window, div, prelude::*, px,
};

use super::{
    TAB_HEIGHT, TabItem, Workspace, close_button, document_name, insertion_index, label,
    moved_index, tab_details, tab_face, tab_shell, terminal_details,
};
use crate::agents::chat::DraggedClaudeChat;
use crate::base::components::{self as ui, GAP, RADIUS_MD};
use crate::base::icons::{IconName, file_icon, icon};
use crate::base::motion::TransitionExt;
use crate::base::theme::{self, Theme, UiColors};
use crate::editor::Editor;
use crate::editor::diff_view::DiffView;
use crate::editor::merge_view::MergeView;
use crate::git::log::GitLogView;
use crate::git::window::DraggedLogTab;
use crate::i18n::tr;
use crate::media::image_view::{self, ImageView};
use crate::plugins::ToolKey;
use crate::plugins::view::PluginView;
use crate::terminal::TerminalGroup;
use crate::terminal::api::DraggedTerminal;

/// The tab strip inside the editor island, and the tabs themselves.
pub(super) const TAB_BAR_HEIGHT: f32 = 40.;

/// The tab strip's inset and the gap between tabs.
pub(super) const TAB_STRIP_INSET: f32 = 6.;
pub(super) const TAB_GAP: f32 = 4.;

/// A file tab being dragged along the tab strip: it is also the label next to the pointer.
#[derive(Clone)]
pub(crate) struct DraggedEditorTab {
    pub(crate) editor: Entity<Editor>,
    name: SharedString,
}

impl Workspace {
    pub(super) fn render_tab_bar(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let details = self.tab_details(cx);
        let ids: Vec<EntityId> = self.tabs.iter().map(|tab| tab.item.entity_id()).collect();
        let faces = self
            .tabs
            .iter()
            .zip(&details)
            .enumerate()
            .map(|(index, (tab, detail))| {
                let face = tab_face(&tab.item, index == self.active, detail, ui, cx);
                (tab.item.entity_id(), face)
            })
            .collect();
        self.tab_strip.prepare(faces, window);
        let drop = self.tab_drop;
        let count = self.tabs.len();
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .zip(details)
            .enumerate()
            .map(|(index, (tab, detail))| match &tab.item {
                TabItem::Editor(editor) => self
                    .render_editor_tab(index, editor, detail, cx)
                    .into_any_element(),
                TabItem::Terminal(group) => self
                    .render_terminal_tab(index, group, detail, cx)
                    .into_any_element(),
                TabItem::Diff(view) => self.render_diff_tab(index, view, cx).into_any_element(),
                TabItem::Merge(view) => self.render_merge_tab(index, view, cx).into_any_element(),
                TabItem::Log(view) => self.render_log_tab(index, view, cx).into_any_element(),
                TabItem::Claude(chat) => self.render_claude_tab(index, chat, cx).into_any_element(),
                TabItem::Image(view) => self.render_image_tab(index, view, cx).into_any_element(),
                TabItem::Plugin(key, view) => self
                    .render_plugin_tab(index, *key, view, cx)
                    .into_any_element(),
            })
            // One element per tab (the scroll handle counts them): it glides and pops in, and the
            // tabs part where a dragged one would land.
            .zip(&ids)
            .enumerate()
            .map(|(index, (tab, id))| {
                let room = crate::base::tab_strip::Room::at(index, count, drop);
                self.tab_strip.tab(*id, room, tab)
            })
            .collect();
        // The highlight of the active tab and the marker of a dragged one, behind the tabs:
        // painted after layout, where the tabs are drawn.
        let highlight =
            self.tab_strip
                .highlight(ids.get(self.active).copied(), drop, RADIUS_MD, ui);
        div()
            .relative()
            .flex_none()
            .h(px(TAB_BAR_HEIGHT))
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedTerminal>, _, cx| {
                    this.drag_over_tabs(event.event.position, event.bounds, cx)
                }),
            )
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedEditorTab>, _, cx| {
                    this.drag_over_tabs(event.event.position, event.bounds, cx)
                }),
            )
            .on_drop(cx.listener(|this, dragged: &DraggedTerminal, window, cx| {
                this.drop_terminal(dragged.group.clone(), window, cx)
            }))
            .on_drop(cx.listener(|this, dragged: &DraggedEditorTab, window, cx| {
                this.drop_editor_tab(dragged.editor.clone(), window, cx)
            }))
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedLogTab>, _, cx| {
                    this.drag_over_tabs(event.event.position, event.bounds, cx)
                }),
            )
            .on_drop(cx.listener(|this, dragged: &DraggedLogTab, window, cx| {
                this.drop_log(dragged.view.clone(), window, cx)
            }))
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedClaudeChat>, _, cx| {
                    this.drag_over_tabs(event.event.position, event.bounds, cx)
                }),
            )
            .on_drop(
                cx.listener(|this, dragged: &DraggedClaudeChat, window, cx| {
                    this.drop_claude(dragged.chat.clone(), window, cx)
                }),
            )
            // The line under the tabs runs from edge to edge of the island, inset from the rounded
            // corners; a Flat panel has no corners to keep away from (part 10.4).
            .child({
                let inset = match ui::style(cx) {
                    crate::base::settings::UiStyle::Islands => GAP,
                    crate::base::settings::UiStyle::Flat => 0.,
                };
                div()
                    .absolute()
                    .left(px(inset))
                    .right(px(inset))
                    .bottom_0()
                    .h(px(1.))
                    .bg(ui.divider)
            })
            .child(highlight)
            .child(
                div()
                    .id("tabs")
                    .size_full()
                    .px(px(TAB_STRIP_INSET))
                    .flex()
                    .items_center()
                    .gap(px(TAB_GAP))
                    .overflow_x_scroll()
                    .track_scroll(&self.tab_scroll)
                    .children(tabs)
                    .children(self.tab_strip.ghosts(window)),
            )
    }

    /// The dimmed label after a tab's name: for files with the same name, their directories; for
    /// terminal tabs with the same process, their working directories.
    fn tab_details(&self, cx: &App) -> Vec<Option<String>> {
        let paths: Vec<Option<PathBuf>> = self
            .tabs
            .iter()
            .map(|tab| {
                let editor = tab.item.editor()?;
                editor.read(cx).document.path().map(Path::to_path_buf)
            })
            .collect();
        let terminals: Vec<Option<(SharedString, Option<PathBuf>)>> = self
            .tabs
            .iter()
            .map(|tab| {
                let group = tab.item.terminal()?.read(cx);
                let view = group.active_view();
                Some((group.title(cx), view.read(cx).cwd.clone()))
            })
            .collect();
        tab_details(&paths)
            .into_iter()
            .zip(terminal_details(&terminals))
            .map(|(file, terminal)| file.or(terminal))
            .collect()
    }

    fn render_editor_tab(
        &self,
        index: usize,
        editor: &Entity<Editor>,
        detail: Option<String>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let document = &editor.read(cx).document;
        let active = index == self.active;
        let (activate, close) = (editor.clone(), editor.clone());
        let name = document.display_name();
        let title = document_name(document);
        let file = file_icon(&name, &ui);
        let dragged = DraggedEditorTab {
            editor: editor.clone(),
            name: title.clone().into(),
        };
        let dot = document.is_modified().then_some(ui.modified);
        let status_color = document
            .path()
            .and_then(|path| crate::git::file_color(&self.git, path, &ui, cx));
        let menu_for = editor.clone();
        tab_shell(editor.entity_id(), active, ui)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    this.activate_editor(&activate, window, cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_tab_menu(&menu_for, event.position, window, cx)
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseUpEvent, window, cx| {
                    this.close_tab(close.clone(), window, cx)
                }),
            )
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .child(file.render().size(px(14.)))
            // The label's git color fades as the file's status changes; settled without one,
            // it takes the tab's own color (and its hover). Activation draws it anew: no fade.
            .child({
                let plain = if active { ui.foreground } else { ui.text_muted };
                label(&title).with_transition(
                    if active { "label-active" } else { "label" },
                    status_color.unwrap_or(plain),
                    crate::base::motion::FADE,
                    move |label, color| match color == plain {
                        true => label,
                        false => label.text_color(color),
                    },
                )
            })
            .children(detail.map(|detail| label(&detail).text_color(ui.dim)))
            .child(close_button(
                TabItem::Editor(editor.clone()),
                active,
                dot,
                cx,
            ))
    }

    /// A diff tab: the diff icon, the file name, "diff"; a dot while the working copy it opened
    /// without a tab has unsaved changes.
    fn render_diff_tab(
        &self,
        index: usize,
        view: &Entity<DiffView>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let active = index == self.active;
        let title = view.read(cx).title();
        // A proposal reads "main.rs — Claude" (or a plugin's title), with its owner's mark.
        let proposal = view.read(cx).is_proposal();
        let proposal_icon = view.read(cx).proposal_icon();
        let dot = TabItem::Diff(view.clone())
            .is_modified(cx)
            .then_some(ui.modified);
        let (activate, close) = (view.clone(), view.clone());
        tab_shell(view.entity_id(), active, ui)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    let index = this
                        .tabs
                        .iter()
                        .position(|tab| tab.item.diff() == Some(&activate));
                    if let Some(index) = index {
                        this.activate(index, window, cx);
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseUpEvent, window, cx| {
                    this.close_diff_tab(close.clone(), window, cx)
                }),
            )
            .child(match proposal_icon {
                Some(glyph) => icon(glyph, ui.accent_text).size(px(14.)),
                None => icon(IconName::Diff, ui.vcs_modified).size(px(14.)),
            })
            .child(label(&title))
            .when(!proposal, |tab| {
                tab.child(label(tr("diff")).text_color(ui.dim))
            })
            .child(close_button(TabItem::Diff(view.clone()), active, dot, cx))
    }

    /// A tab of the Git window in the editor area: the log or a history; it can be dragged back.
    fn render_log_tab(
        &self,
        index: usize,
        view: &Entity<GitLogView>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let active = index == self.active;
        let title = view.read(cx).title();
        let is_log = *view.read(cx).scope() == crate::git::log::LogScope::All;
        let (activate, close) = (view.clone(), view.clone());
        let dragged = DraggedLogTab {
            view: view.clone(),
            title: title.clone(),
        };
        tab_shell(view.entity_id(), active, ui)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    if let Some(index) = this.index_of_log(&activate) {
                        this.activate(index, window, cx);
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseUpEvent, window, cx| {
                    this.close_item(TabItem::Log(close.clone()), window, cx)
                }),
            )
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .child(
                icon(
                    if is_log {
                        IconName::Commit
                    } else {
                        IconName::History
                    },
                    ui.accent,
                )
                .size(px(14.)),
            )
            .child(label(&title))
            .child(close_button(TabItem::Log(view.clone()), active, None, cx))
    }

    /// A picture's tab: the file's icon and name (a chat's picture — its name).
    fn render_image_tab(
        &self,
        index: usize,
        view: &Entity<ImageView>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let active = index == self.active;
        let title = view.read(cx).title();
        // An SVG open as text too: the picture's tab says it is the preview.
        let preview = view
            .read(cx)
            .path()
            .is_some_and(|path| image_view::is_svg(path) && self.text_tab_of(path, cx).is_some());
        let (activate, close) = (view.clone(), view.clone());
        tab_shell(view.entity_id(), active, ui)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    if let Some(index) = this
                        .tabs
                        .iter()
                        .position(|tab| tab.item.image() == Some(&activate))
                    {
                        this.activate(index, window, cx);
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseUpEvent, window, cx| {
                    this.close_item(TabItem::Image(close.clone()), window, cx)
                }),
            )
            .child(file_icon(&title, &ui).render().size(px(14.)))
            .child(label(&title))
            .when(preview, |tab| {
                tab.child(div().text_color(ui.dim).child(tr("Preview")))
            })
            .child(close_button(TabItem::Image(view.clone()), active, None, cx))
    }

    /// A plugin window's tab: the window's icon (the plugin's own, else a puzzle piece) and its
    /// title (`ui.set-title`).
    fn render_plugin_tab(
        &self,
        index: usize,
        key: ToolKey,
        view: &Entity<PluginView>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let active = index == self.active;
        let title = view.read(cx).title();
        let tool = self.plugins.read(cx).tool_window(key);
        let icon_path = tool
            .and_then(|tool| tool.icon.clone())
            .unwrap_or_else(|| IconName::Puzzle.path().into());
        // The plugin's mark (`ui.set-badge`, API 0.5): an accent dot after the title.
        let dot = tool.and_then(|tool| tool.badge.as_ref()).map(|_| ui.accent);
        tab_shell(view.entity_id(), active, ui)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    if let Some(index) = this.index_of_plugin_tab(key) {
                        this.activate(index, window, cx);
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseUpEvent, window, cx| {
                    this.hide_plugin_tab(key, window, cx)
                }),
            )
            .child(
                gpui::svg()
                    .path(icon_path)
                    .size(px(14.))
                    .flex_none()
                    .text_color(ui.accent),
            )
            .child(label(&title))
            .child(close_button(
                TabItem::Plugin(key, view.clone()),
                active,
                dot,
                cx,
            ))
    }

    /// The merge tool's tab: the file name, "merge", a dot while the result isn't applied.
    fn render_merge_tab(
        &self,
        index: usize,
        view: &Entity<MergeView>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let active = index == self.active;
        let title = view.read(cx).title();
        let dot = view.read(cx).is_modified(cx).then_some(ui.modified);
        let (activate, close) = (view.clone(), view.clone());
        tab_shell(view.entity_id(), active, ui)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    let index = this
                        .tabs
                        .iter()
                        .position(|tab| tab.item.merge() == Some(&activate));
                    if let Some(index) = index {
                        this.activate(index, window, cx);
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseUpEvent, window, cx| {
                    this.close_merge_tab(close.clone(), window, cx)
                }),
            )
            .child(icon(IconName::Merge, ui.vcs_conflict).size(px(14.)))
            .child(label(&title))
            .child(label(tr("merge")).text_color(ui.dim))
            .child(close_button(TabItem::Merge(view.clone()), active, dot, cx))
    }

    /// A terminal tab: the process of its active terminal, a mark when the bell rang while it was
    /// in the background.
    fn render_terminal_tab(
        &self,
        index: usize,
        group: &Entity<TerminalGroup>,
        detail: Option<String>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let active = index == self.active;
        let title = group.read(cx).title(cx);
        let dot = (!active && group.read(cx).has_bell()).then_some(ui.warning);
        let (activate, close) = (group.clone(), group.clone());
        let dragged = DraggedTerminal {
            group: group.clone(),
            title: title.clone(),
        };
        tab_shell(group.entity_id(), active, ui)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    if let Some(index) = this.index_of_terminal(&activate) {
                        this.activate(index, window, cx);
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseUpEvent, window, cx| {
                    this.close_terminal_tab(close.clone(), window, cx)
                }),
            )
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .child(icon(IconName::Terminal, ui.green).size(px(14.)))
            .child(label(&title))
            .children(detail.map(|detail| label(&detail).text_color(ui.dim)))
            .child(close_button(
                TabItem::Terminal(group.clone()),
                active,
                dot,
                cx,
            ))
    }

    // --- Dragging tabs ---

    /// A tab is dragged over the tab strip: the marker follows the insertion point; outside the
    /// strip, it goes away.
    fn drag_over_tabs(
        &mut self,
        position: Point<Pixels>,
        bounds: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let index = bounds.contains(&position).then(|| {
            let centers: Vec<Pixels> = (0..self.tabs.len())
                .filter_map(|index| self.tab_scroll.bounds_for_item(index))
                .map(|tab| tab.center().x)
                .collect();
            insertion_index(&centers, position.x)
        });
        if index != self.tab_drop {
            self.tab_drop = index;
            cx.notify();
        }
    }

    /// A terminal tab dropped on the tab strip: one of its own tabs moves along the strip; one from
    /// the panel joins the tabs where the marker shows.
    fn drop_terminal(
        &mut self,
        group: Entity<TerminalGroup>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = self.take_tab_drop();
        match self.index_of_terminal(&group) {
            Some(from) => self.move_tab(from, index, window, cx),
            None => self.move_terminal_to_editor(group, Some(index), window, cx),
        }
    }

    fn drop_editor_tab(
        &mut self,
        editor: Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = self.take_tab_drop();
        if let Some(from) = self.index_of(&editor) {
            self.move_tab(from, index, window, cx);
        }
    }

    /// A tab dropped on the strip: where it lands (at the end without a marker). The tabs are at
    /// once where it put them (`TabStrip::settle`).
    pub(super) fn take_tab_drop(&mut self) -> usize {
        self.tab_strip.settle();
        self.tab_drop.take().unwrap_or(self.tabs.len())
    }

    /// Moves a tab to an insertion point (an index between the tabs before the move) and activates
    /// it.
    pub(super) fn move_tab(
        &mut self,
        from: usize,
        to: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let to = moved_index(from, to);
        let tab = self.tabs.remove(from);
        let to = to.min(self.tabs.len());
        self.tabs.insert(to, tab);
        self.activate(to, window, cx);
    }
}

impl Render for DraggedEditorTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let file = file_icon(&self.name, &ui);
        // Lifted off the strip: it grows in under the pointer.
        let preview = div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(TAB_HEIGHT))
            .pl_2p5()
            .pr_3()
            .rounded(px(RADIUS_MD))
            // Opaque: the label floats over the tabs, and their text must not show through.
            .bg(UiColors::tint(ui.elevated, 1.))
            .border_1()
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui))
            .font_family(theme::UI_FONT)
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground)
            .child(file.render().size(px(14.)))
            .child(self.name.clone());
        crate::base::motion::Appear::pop((0.5, 0.5)).apply("dragged-tab", preview)
    }
}

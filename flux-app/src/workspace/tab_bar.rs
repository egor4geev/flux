use std::path::{Path, PathBuf};

use gpui::{
    AnyElement, App, Context, Div, Entity, EntityId, MouseButton, MouseDownEvent, MouseUpEvent,
    SharedString, Stateful, Window, div, prelude::*, px,
};

use super::areas::{DraggedTab, DropZone};
use super::tabs::TabLook;
use super::{
    TabArea, TabItem, Workspace, document_name, label, moved_index, plugin_tab_icon, tab_details,
    tab_face, tab_name, tab_shell, terminal_details,
};
use crate::base::components::{self as ui, GAP, RADIUS_MD};
use crate::base::icons::{IconName, file_icon, icon, icon_at};
use crate::base::motion::TransitionExt;
use crate::base::theme::{Theme, UiColors};
use crate::editor::diff_view::DiffView;
use crate::editor::merge_view::MergeView;
use crate::editor::{DraggedEditorTab, Editor};
use crate::git::log::GitLogView;
use crate::git::window::DraggedLogTab;
use crate::i18n::tr;
use crate::media::image_view::{self, ImageView};
use crate::plugins::ToolKey;
use crate::plugins::view::PluginView;
use crate::terminal::TerminalGroup;
use crate::terminal::api::DraggedTerminal;

/// The tab strip's inset and the gap between tabs.
pub(super) const TAB_STRIP_INSET: f32 = 6.;
pub(super) const TAB_GAP: f32 = 4.;

impl Workspace {
    /// The strip of an area: its tabs — folded, those of all areas — and, in a side one, the way
    /// out of it.
    pub(super) fn render_tab_bar(
        &self,
        area: TabArea,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let metrics = ui::metrics(cx);
        let places = self.areas.strip(&self.tab_places(), area);
        let details = self.tab_details(cx);
        let strip = self.tab_strip.of(area);
        let id_of = |index: &usize| self.tabs[*index].item.entity_id();
        let faces = self.tab_faces(&places, &details, ui, cx);
        strip.motion.prepare(faces, window);
        let drop = self
            .tab_drop
            .filter(|drop| drop.zone == DropZone::Strip(area))
            .and_then(|drop| drop.place);
        // One element per tab (the scroll handle counts them): it glides and pops in, and the
        // tabs part where a dragged one would land.
        let tabs: Vec<_> = places
            .iter()
            .enumerate()
            .map(|(place, index)| {
                let room = crate::base::tab_strip::Room::at(place, places.len(), drop);
                let tab = self.render_tab(*index, details[*index].clone(), cx);
                let tab = div().h(px(metrics.tab)).child(tab);
                strip.motion.tab(id_of(index), room, tab)
            })
            .collect();
        // The highlight of the tab in sight — gray in an area without the keyboard — and the marker
        // of a dragged one, behind the tabs: painted after layout, where the tabs are drawn.
        let in_sight = places
            .iter()
            .find(|index| self.tab_look(**index).in_sight());
        let highlight = UiColors {
            accent_soft: match in_sight.map(|index| self.tab_look(*index)) {
                Some(TabLook::Shown) => ui.hover,
                _ => ui.accent_soft,
            },
            ..ui
        };
        let highlight = strip
            .motion
            .highlight(in_sight.map(id_of), drop, RADIUS_MD, highlight);
        let row = div()
            .id(match area {
                TabArea::Left => "tabs-left",
                TabArea::Center => "tabs",
                TabArea::Right => "tabs-right",
            })
            .flex_1()
            .min_w_0()
            .h_full()
            .px(px(TAB_STRIP_INSET))
            .flex()
            .items_center()
            .gap(px(TAB_GAP))
            .overflow_x_scroll()
            .track_scroll(&strip.scroll)
            .children(tabs)
            .children(strip.motion.ghosts(window));
        let bar = div()
            .relative()
            .flex_none()
            .h(px(metrics.tab_strip))
            .flex()
            .items_center()
            // The window's root takes the keyboard on a click nobody claimed: not from a tab that has
            // just got it, nor from the menu of a tab.
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            // Past the tabs a click brings the keyboard to the area; a tab takes its own.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    this.enter_area(area, true, window, cx)
                }),
            );
        let bar = Self::follow_drags(bar, DropZone::Strip(area), cx);
        Self::accept_drops(bar, cx)
            .child(tab_strip_line(ui, cx))
            .child(highlight)
            .child(row)
            .child(
                self.strip_buttons(area, ui, cx)
                    .pl(px(TAB_GAP))
                    .pr(px(TAB_STRIP_INSET)),
            )
    }

    /// What the ghosts of the tabs at `places` look like when they close.
    fn tab_faces(
        &self,
        places: &[usize],
        details: &[Option<String>],
        ui: UiColors,
        cx: &App,
    ) -> Vec<(EntityId, crate::base::tab_strip::Face)> {
        let plugins = self.plugins.read(cx);
        places
            .iter()
            .map(|index| {
                let item = &self.tabs[*index].item;
                let look = self.tab_look(*index);
                let face = tab_face(item, look, &details[*index], plugins, ui, cx);
                (item.entity_id(), face)
            })
            .collect()
    }

    fn render_tab(&self, index: usize, detail: Option<String>, cx: &Context<Self>) -> AnyElement {
        match &self.tabs[index].item {
            TabItem::Editor(editor) => self
                .render_editor_tab(index, editor, detail, cx)
                .into_any_element(),
            TabItem::Terminal(group) => self
                .render_terminal_tab(index, group, detail, cx)
                .into_any_element(),
            TabItem::Diff(view) => self.render_diff_tab(index, view, cx).into_any_element(),
            TabItem::Merge(view) => self.render_merge_tab(index, view, cx).into_any_element(),
            TabItem::Log(view) => self.render_log_tab(index, view, cx).into_any_element(),
            TabItem::Agent(chat) => self.render_claude_tab(index, chat, cx).into_any_element(),
            TabItem::Image(view) => self.render_image_tab(index, view, cx).into_any_element(),
            TabItem::Plugin(key, view) => self
                .render_plugin_tab(index, *key, view, cx)
                .into_any_element(),
        }
    }

    /// What tabs without a document share: the right button's menu, and for those nothing outside
    /// the areas takes, dragging.
    fn with_menu(tab: Stateful<Div>, id: EntityId, cx: &Context<Self>) -> Stateful<Div> {
        tab.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.open_item_menu(id, event.position, window, cx)
            }),
        )
    }

    fn with_drag(&self, tab: Stateful<Div>, index: usize, cx: &Context<Self>) -> Stateful<Div> {
        let item = &self.tabs[index].item;
        let dragged = DraggedTab {
            id: item.entity_id(),
            face: tab_face(
                item,
                TabLook::Shown,
                &None,
                self.plugins.read(cx),
                Theme::ui(cx),
                cx,
            ),
        };
        tab.on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
    }

    /// The dimmed label after a tab's name: for files with the same name, their directories; for
    /// terminal tabs with the same process, their working directories.
    fn tab_details(&self, cx: &App) -> Vec<Option<String>> {
        let paths: Vec<Option<PathBuf>> = self
            .tabs
            .iter()
            .map(|tab| {
                let editor = tab.item.editor()?;
                editor.read(cx).document().path().map(Path::to_path_buf)
            })
            .collect();
        let terminals: Vec<Option<(SharedString, Option<PathBuf>)>> = self
            .tabs
            .iter()
            .map(|tab| {
                let group = tab.item.terminal()?.read(cx);
                let view = group.active_view();
                Some((
                    group.title(cx),
                    view.read(cx)
                        .displayed_cwd()
                        .map(std::path::Path::to_path_buf),
                ))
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
        let document = editor.read(cx).document();
        let look = self.tab_look(index);
        let (activate, close) = (editor.clone(), editor.clone());
        let name = document.display_name();
        let title = document_name(document);
        let file = file_icon(&name, &ui);
        let dragged = DraggedEditorTab {
            editor: editor.clone(),
            name: title.clone().into(),
        };
        let dot = document.is_modified().then_some(ui.accent);
        let status_color = document
            .path()
            .and_then(|path| crate::git::file_color(&self.git, path, &ui, cx));
        let menu_for = editor.clone();
        let full = match document.path() {
            Some(path) => flux_platform::paths::tilde(path),
            None => title.clone(),
        };
        tab_shell(editor.entity_id(), look, ui)
            .tooltip(ui::tooltip(full, None))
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
                let plain = match look.in_sight() {
                    true => ui.foreground,
                    false => ui.text_muted,
                };
                tab_name(&title).with_transition(
                    match look.in_sight() {
                        true => "label-active",
                        false => "label",
                    },
                    status_color.unwrap_or(plain),
                    crate::base::motion::FADE,
                    move |label, color| match color == plain {
                        true => label,
                        false => label.text_color(color),
                    },
                )
            })
            .children(detail.map(|detail| label(&detail).text_color(ui.dim)))
            .child(self.close_button(TabItem::Editor(editor.clone()), look, dot, cx))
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
        let look = self.tab_look(index);
        let title = view.read(cx).title();
        // A proposal reads "main.rs — Claude" (or a plugin's title), with its owner's mark.
        let proposal = view.read(cx).is_proposal();
        let proposal_icon = view.read(cx).proposal_icon();
        let full = flux_platform::paths::tilde(view.read(cx).path());
        let dot = TabItem::Diff(view.clone())
            .is_modified(cx)
            .then_some(ui.accent);
        let (activate, close) = (view.clone(), view.clone());
        let shell = Self::with_menu(tab_shell(view.entity_id(), look, ui), view.entity_id(), cx);
        self.with_drag(shell, index, cx)
            .tooltip(ui::tooltip(full, None))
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
            .child(tab_name(&title))
            .when(!proposal, |tab| {
                tab.child(label(tr("diff")).text_color(ui.dim))
            })
            .child(self.close_button(TabItem::Diff(view.clone()), look, dot, cx))
    }

    /// A tab of the Git window in the editor area: the log or a history; it can be dragged back.
    fn render_log_tab(
        &self,
        index: usize,
        view: &Entity<GitLogView>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let look = self.tab_look(index);
        let title = view.read(cx).title();
        let is_log = *view.read(cx).scope() == crate::git::log::LogScope::All;
        let (activate, close) = (view.clone(), view.clone());
        let dragged = DraggedLogTab {
            view: view.clone(),
            title: title.clone(),
        };
        Self::with_menu(tab_shell(view.entity_id(), look, ui), view.entity_id(), cx)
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
            .child(tab_name(&title))
            .child(self.close_button(TabItem::Log(view.clone()), look, None, cx))
    }

    /// A picture's tab: the file's icon and name (a chat's picture — its name).
    fn render_image_tab(
        &self,
        index: usize,
        view: &Entity<ImageView>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let look = self.tab_look(index);
        let title = view.read(cx).title();
        let full = match view.read(cx).path() {
            Some(path) => flux_platform::paths::tilde(path),
            None => title.to_string(),
        };
        // An SVG open as text too: the picture's tab says it is the preview.
        let preview = view
            .read(cx)
            .path()
            .is_some_and(|path| image_view::is_svg(path) && self.text_tab_of(path, cx).is_some());
        let (activate, close) = (view.clone(), view.clone());
        let shell = Self::with_menu(tab_shell(view.entity_id(), look, ui), view.entity_id(), cx);
        self.with_drag(shell, index, cx)
            .tooltip(ui::tooltip(full, None))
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
            .child(tab_name(&title))
            .when(preview, |tab| {
                tab.child(div().text_color(ui.dim).child(tr("Preview")))
            })
            .child(self.close_button(TabItem::Image(view.clone()), look, None, cx))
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
        let look = self.tab_look(index);
        let title = view.read(cx).title();
        let plugins = self.plugins.read(cx);
        let tool = plugins.tool_window(key);
        let full = title.clone();
        // The plugin's mark (`ui.set-badge`, API 0.5): an accent dot after the title.
        let dot = tool.and_then(|tool| tool.badge.as_ref()).map(|_| ui.accent);
        let shell = Self::with_menu(tab_shell(view.entity_id(), look, ui), view.entity_id(), cx);
        self.with_drag(shell, index, cx)
            .tooltip(ui::tooltip(full, None))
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
            .child(icon_at(plugin_tab_icon(plugins, key), ui.accent).size(px(14.)))
            .child(tab_name(&title))
            .child(self.close_button(TabItem::Plugin(key, view.clone()), look, dot, cx))
    }

    /// The merge tool's tab: the file name, "merge", a dot while the result isn't applied.
    fn render_merge_tab(
        &self,
        index: usize,
        view: &Entity<MergeView>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let look = self.tab_look(index);
        let title = view.read(cx).title();
        let dot = view.read(cx).is_modified(cx).then_some(ui.accent);
        let full = flux_platform::paths::tilde(view.read(cx).path());
        let (activate, close) = (view.clone(), view.clone());
        let shell = Self::with_menu(tab_shell(view.entity_id(), look, ui), view.entity_id(), cx);
        self.with_drag(shell, index, cx)
            .tooltip(ui::tooltip(full, None))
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
            .child(tab_name(&title))
            .child(label(tr("merge")).text_color(ui.dim))
            .child(self.close_button(TabItem::Merge(view.clone()), look, dot, cx))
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
        let look = self.tab_look(index);
        let title = group.read(cx).title(cx);
        let dot = (!look.in_sight() && group.read(cx).has_bell()).then_some(ui.warning);
        let (activate, close) = (group.clone(), group.clone());
        let dragged = DraggedTerminal {
            group: group.clone(),
            title: title.clone(),
        };
        Self::with_menu(
            tab_shell(group.entity_id(), look, ui),
            group.entity_id(),
            cx,
        )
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
        .child(tab_name(&title))
        .children(detail.map(|detail| label(&detail).text_color(ui.dim)))
        .child(self.close_button(TabItem::Terminal(group.clone()), look, dot, cx))
    }

    // --- Dragging tabs ---

    /// A terminal tab dropped on the tab strip: one of its own tabs moves along the strip; one from
    /// the panel joins the tabs where the marker shows.
    pub(super) fn drop_terminal(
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

    /// A tab dropped on an area: where it lands among the tabs (at the end without a marker), and
    /// the area it lands in ([`TabAreas::land_in`](super::TabAreas::land_in)). The tabs are at once
    /// where it put them (`TabStrip::settle`).
    pub(super) fn take_tab_drop(&mut self) -> usize {
        let Some(drop) = self.tab_drop.take() else {
            return self.tabs.len();
        };
        self.areas.land_in(drop.area);
        let DropZone::Strip(strip) = drop.zone else {
            return drop.to;
        };
        self.tab_strip.of(strip).motion.settle();
        drop.to
    }

    /// Moves a tab to an insertion point (an index between the tabs before the move), into the area
    /// it lands in, and activates it.
    pub(super) fn move_tab(
        &mut self,
        from: usize,
        to: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let places = self.tab_places();
        let area = self.areas.take_landing().unwrap_or(places[from].1);
        if area != places[from].1 {
            // Where it was, its neighbor comes into sight, as if it had closed.
            self.areas.close(&places, from);
        }
        let to = moved_index(from, to);
        let mut tab = self.tabs.remove(from);
        tab.area = area;
        let to = to.min(self.tabs.len());
        self.tabs.insert(to, tab);
        let to = self.pins_first(Some(to)).unwrap_or(to);
        self.activate(to, window, cx);
    }
}

/// The line under the tabs runs from edge to edge of the island, inset from the rounded corners; a
/// Flat panel has no corners to keep away from (part 10.4).
fn tab_strip_line(ui: UiColors, cx: &App) -> impl IntoElement + use<> {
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
}

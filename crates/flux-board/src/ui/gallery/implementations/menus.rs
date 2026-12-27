//! Anchored dropdown menus for gallery filters, sorting, and preview viewer actions.

use flux_base::components::{self as ui, RADIUS_POPUP};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion::Appear;
use flux_base::popup;
use flux_base::theme::{Theme, UiColors};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Corner, MouseButton, MouseDownEvent, Pixels, Point, Window,
    anchored, deferred, div, px,
};

use crate::api::gallery::{BoardCategory, GalleryEvent, GallerySort, GalleryWhenFilter};
use crate::model::enums::gallery_project_filter::GalleryProjectFilter;
use crate::model::implementations::gallery_dates::when_filter_label;
use crate::model::implementations::gallery_filter::{unique_agents, unique_projects};
use crate::ui::gallery::enums::gallery_menu_action::GalleryMenuAction;
use crate::ui::gallery::enums::gallery_menu_item::GalleryMenuItem;
use crate::ui::gallery::enums::gallery_menu_kind::GalleryMenuKind;
use crate::ui::gallery::implementations::empty::agent_mark;
use crate::ui::gallery::structs::board_gallery::BoardGallery;
use crate::ui::gallery::structs::gallery_menu_state::GalleryMenuState;

const MENU_MIN_WIDTH: f32 = 196.;
const MENU_PADDING: f32 = 6.;
const ITEM_HEIGHT: f32 = 28.;
const ITEM_ICON: f32 = 14.;

impl BoardGallery {
    /// Opens or toggles a dropdown menu anchored at `position`.
    pub(in crate::ui::gallery) fn toggle_menu(
        &mut self,
        kind: GalleryMenuKind,
        position: Point<Pixels>,
        open_upward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_some_and(|m| m.kind == kind) {
            self.menu = None;
            cx.notify();
            return;
        }
        let items = self.build_menu_items(kind);
        let selected = items
            .iter()
            .position(|it| matches!(it, GalleryMenuItem::Entry { checked: true, .. }))
            .or_else(|| {
                items
                    .iter()
                    .position(|it| matches!(it, GalleryMenuItem::Entry { .. }))
            });
        self.menu = Some(GalleryMenuState {
            kind,
            position,
            open_upward,
            items,
            selected,
        });
        window.focus(&self.focus_handle);
        cx.notify();
    }

    pub(in crate::ui::gallery) fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    pub(in crate::ui::gallery) fn step_menu(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(menu) = &mut self.menu else {
            return;
        };
        let selectable: Vec<usize> = menu
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| matches!(item, GalleryMenuItem::Entry { .. }).then_some(i))
            .collect();
        if selectable.is_empty() {
            return;
        }
        let next = match menu
            .selected
            .and_then(|cur| selectable.iter().position(|&i| i == cur))
        {
            Some(pos) if forward => selectable[(pos + 1) % selectable.len()],
            Some(pos) => selectable[(pos + selectable.len() - 1) % selectable.len()],
            None if forward => selectable[0],
            None => *selectable.last().unwrap_or(&0),
        };
        menu.selected = Some(next);
        cx.notify();
    }

    pub(in crate::ui::gallery) fn confirm_menu(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let action = self.menu.as_ref().and_then(|menu| {
            let idx = menu.selected?;
            match menu.items.get(idx) {
                Some(GalleryMenuItem::Entry { action, .. }) => Some(action.clone()),
                _ => None,
            }
        });
        if let Some(action) = action {
            self.run_menu_action(action, window, cx);
        }
    }

    fn build_menu_items(&self, kind: GalleryMenuKind) -> Vec<GalleryMenuItem> {
        match kind {
            GalleryMenuKind::Project => self.project_menu_items(),
            GalleryMenuKind::Category => self.category_menu_items(),
            GalleryMenuKind::When => self.when_menu_items(),
            GalleryMenuKind::Agent => self.agent_menu_items(),
            GalleryMenuKind::Sort => self.sort_menu_items(),
            GalleryMenuKind::ViewerAsk => vec![
                entry(
                    tr("In current chat"),
                    false,
                    Some(IconName::Chat),
                    None,
                    false,
                    GalleryMenuAction::AskInCurrentChat,
                ),
                entry(
                    tr("In new chat"),
                    false,
                    Some(IconName::Plus),
                    None,
                    false,
                    GalleryMenuAction::AskInNewChat,
                ),
            ],
            GalleryMenuKind::ViewerMore => self.viewer_more_items(),
        }
    }

    fn project_menu_items(&self) -> Vec<GalleryMenuItem> {
        let mut items = vec![entry(
            tr("All"),
            self.filters.project == GalleryProjectFilter::All,
            None,
            None,
            false,
            GalleryMenuAction::SetProject(GalleryProjectFilter::All),
        )];
        let has_shared = self.boards.iter().any(|b| b.is_shared());
        if has_shared {
            items.push(entry(
                tr("Shared"),
                self.filters.project == GalleryProjectFilter::Shared,
                None,
                None,
                false,
                GalleryMenuAction::SetProject(GalleryProjectFilter::Shared),
            ));
        }
        let projects = unique_projects(&self.boards);
        if !projects.is_empty() {
            items.push(GalleryMenuItem::Separator);
            for project in projects {
                let target = GalleryProjectFilter::Project {
                    path: project.path,
                    name: project.name,
                };
                let checked = self.filters.project == target;
                items.push(entry(
                    project.label,
                    checked,
                    None,
                    None,
                    false,
                    GalleryMenuAction::SetProject(target),
                ));
            }
        }
        items
    }

    fn category_menu_items(&self) -> Vec<GalleryMenuItem> {
        let mut items = vec![
            entry(
                tr("All"),
                self.filters.category.is_none(),
                None,
                None,
                false,
                GalleryMenuAction::SetCategory(None),
            ),
            GalleryMenuItem::Separator,
        ];
        for category in BoardCategory::FILTER_ALL {
            items.push(entry(
                category.label(),
                self.filters.category == Some(category),
                None,
                None,
                false,
                GalleryMenuAction::SetCategory(Some(category)),
            ));
        }
        items
    }

    fn when_menu_items(&self) -> Vec<GalleryMenuItem> {
        let mut items = vec![
            entry(
                tr("All"),
                self.filters.when.is_none(),
                None,
                None,
                false,
                GalleryMenuAction::SetWhen(None),
            ),
            GalleryMenuItem::Separator,
        ];
        for when in [
            GalleryWhenFilter::Today,
            GalleryWhenFilter::Week,
            GalleryWhenFilter::Month,
            GalleryWhenFilter::Older,
        ] {
            items.push(entry(
                when_filter_label(when),
                self.filters.when == Some(when),
                None,
                None,
                false,
                GalleryMenuAction::SetWhen(Some(when)),
            ));
        }
        items
    }

    fn agent_menu_items(&self) -> Vec<GalleryMenuItem> {
        let mut items = vec![
            entry(
                tr("All"),
                self.filters.agent_id.is_none(),
                None,
                None,
                false,
                GalleryMenuAction::SetAgent(None),
            ),
            GalleryMenuItem::Separator,
        ];
        for (id, name) in unique_agents(&self.boards) {
            let checked = self.filters.agent_id.as_deref() == Some(id.as_str());
            items.push(entry(
                name,
                checked,
                None,
                Some(id.clone()),
                false,
                GalleryMenuAction::SetAgent(Some(id)),
            ));
        }
        items
    }

    fn sort_menu_items(&self) -> Vec<GalleryMenuItem> {
        [
            (GallerySort::Newest, tr("Newest first")),
            (
                GallerySort::LeastRecentlyOpened,
                tr("Least recently opened"),
            ),
            (GallerySort::Title, tr("By title")),
        ]
        .into_iter()
        .map(|(sort, label)| {
            entry(
                label,
                self.filters.sort == sort,
                None,
                None,
                false,
                GalleryMenuAction::SetSort(sort),
            )
        })
        .collect()
    }

    fn viewer_more_items(&self) -> Vec<GalleryMenuItem> {
        let Some(board) = self.viewer_board() else {
            return Vec::new();
        };
        let has_project_target = board.project_path.is_some()
            || self.origin_project_paths.contains_key(&board.id)
            || self.current_project.is_some();
        let project_label = if board.project_name.is_empty() {
            tr("This project only").to_string()
        } else {
            trf("In project {0}", &[&board.project_name])
        };
        let mut items = vec![GalleryMenuItem::Caption(tr("Visible in").into())];
        if has_project_target {
            items.push(entry(
                project_label,
                !board.is_shared(),
                None,
                None,
                false,
                GalleryMenuAction::SetScope(false),
            ));
        }
        items.extend([
            entry(
                tr("All projects"),
                board.is_shared(),
                None,
                None,
                false,
                GalleryMenuAction::SetScope(true),
            ),
            GalleryMenuItem::Separator,
            entry(
                tr("Open source chat"),
                false,
                Some(IconName::Chat),
                None,
                false,
                GalleryMenuAction::OpenSourceChat,
            ),
            GalleryMenuItem::Separator,
            entry(
                tr("Delete board"),
                false,
                Some(IconName::Trash),
                None,
                true,
                GalleryMenuAction::DeleteBoard,
            ),
        ]);
        items
    }

    pub(in crate::ui::gallery) fn run_menu_action(
        &mut self,
        action: GalleryMenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu = None;
        match action {
            GalleryMenuAction::SetProject(project) => {
                self.filters.project = project;
                self.rebuild(cx);
            }
            GalleryMenuAction::SetCategory(category) => {
                self.filters.category = category;
                self.rebuild(cx);
            }
            GalleryMenuAction::SetWhen(when) => {
                self.filters.when = when;
                self.rebuild(cx);
            }
            GalleryMenuAction::SetAgent(agent_id) => {
                self.filters.agent_id = agent_id;
                self.rebuild(cx);
            }
            GalleryMenuAction::SetSort(sort) => {
                self.filters.sort = sort;
                self.rebuild(cx);
            }
            GalleryMenuAction::AskInCurrentChat => {
                if let Some(id) = self.viewer_id.clone() {
                    cx.emit(GalleryEvent::OpenInCurrentChat { id });
                }
            }
            GalleryMenuAction::AskInNewChat => {
                if let Some(id) = self.viewer_id.clone() {
                    cx.emit(GalleryEvent::OpenInNewChat { id });
                }
            }
            GalleryMenuAction::SetScope(shared) => {
                if let Some(id) = self.viewer_id.clone() {
                    self.apply_scope_change(&id, shared, cx);
                }
            }
            GalleryMenuAction::OpenSourceChat => {
                if let Some(id) = self.viewer_id.clone() {
                    cx.emit(GalleryEvent::OpenSourceChat { id });
                }
            }
            GalleryMenuAction::DeleteBoard => {
                if let Some(id) = self.viewer_id.clone() {
                    self.delete_board_with_undo(&id, window, cx);
                }
            }
        }
        window.focus(&self.focus_handle);
        cx.notify();
    }

    /// Renders the open dropdown menu over the gallery as a deferred anchored popover.
    pub(in crate::ui::gallery) fn render_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let ui = Theme::ui(cx);
        let has_marks = menu.items.iter().any(|item| {
            matches!(
                item,
                GalleryMenuItem::Entry { checked: true, .. }
                    | GalleryMenuItem::Entry { icon: Some(_), .. }
                    | GalleryMenuItem::Entry {
                        agent_id: Some(_),
                        ..
                    }
            )
        });
        let rows: Vec<AnyElement> = menu
            .items
            .iter()
            .enumerate()
            .map(|(idx, item)| {
                render_menu_row(idx, item, menu.selected == Some(idx), has_marks, ui, cx)
            })
            .collect();

        let panel = popup::panel(ui)
            .id("gallery-dropdown-menu")
            .occlude()
            .min_w(px(MENU_MIN_WIDTH))
            .max_w(px(280.))
            .p(px(MENU_PADDING))
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, _, cx| {
                this.close_menu(cx);
            }))
            .children(rows);

        let anchor_corner = if menu.open_upward {
            Corner::BottomLeft
        } else {
            Corner::TopLeft
        };
        let origin = if menu.open_upward { (0., 1.) } else { (0., 0.) };
        let place = anchored()
            .position(menu.position)
            .anchor(anchor_corner)
            .snap_to_window_with_margin(px(popup::WINDOW_MARGIN))
            .child(Appear::pop(origin).apply(("gallery-menu-pop", menu.kind as usize), panel));
        Some(deferred(place).with_priority(2).into_any_element())
    }
}

fn entry(
    label: impl Into<gpui::SharedString>,
    checked: bool,
    icon_name: Option<IconName>,
    agent_id: Option<String>,
    danger: bool,
    action: GalleryMenuAction,
) -> GalleryMenuItem {
    GalleryMenuItem::Entry {
        label: label.into(),
        checked,
        icon: icon_name,
        agent_id,
        danger,
        action,
    }
}

fn render_menu_row(
    idx: usize,
    item: &GalleryMenuItem,
    selected: bool,
    has_marks: bool,
    ui: UiColors,
    cx: &mut Context<BoardGallery>,
) -> AnyElement {
    match item {
        GalleryMenuItem::Caption(text) => div()
            .px_2p5()
            .pt_1p5()
            .pb_1()
            .text_size(px(11.5))
            .text_color(ui.dim)
            .child(text.clone())
            .into_any_element(),
        GalleryMenuItem::Separator => ui::divider(ui)
            .flex_none()
            .mx_1p5()
            .my_1()
            .into_any_element(),
        GalleryMenuItem::Entry {
            label,
            checked,
            icon: glyph,
            agent_id,
            danger,
            action,
        } => {
            let text_color = if *danger {
                ui.error
            } else if selected {
                ui.foreground
            } else {
                ui.text_soft
            };
            let hover_text = if *danger { ui.error } else { ui.foreground };
            let mark: Option<AnyElement> = if *checked {
                Some(
                    icon(IconName::Check, ui.accent_text)
                        .size(px(ITEM_ICON))
                        .into_any_element(),
                )
            } else if let Some(agent_id) = agent_id.as_deref() {
                Some(agent_mark(agent_id, ITEM_ICON, ui))
            } else if let Some(name) = glyph {
                let color = if *danger { ui.error } else { ui.text_muted };
                Some(icon(*name, color).size(px(ITEM_ICON)).into_any_element())
            } else {
                None
            };
            let action = action.clone();
            div()
                .id(("gallery-menu-item", idx))
                .flex_none()
                .h(px(ITEM_HEIGHT))
                .px_2p5()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(RADIUS_POPUP - MENU_PADDING))
                .text_size(px(13.))
                .text_color(text_color)
                .cursor_pointer()
                .when(selected, |row| row.bg(ui.pressed))
                .when(!selected, |row| {
                    row.hover(move |s| s.bg(ui.hover).text_color(hover_text))
                })
                .when(has_marks, |row| {
                    row.child(
                        div()
                            .flex_none()
                            .w(px(ITEM_ICON))
                            .flex()
                            .items_center()
                            .justify_center()
                            .children(mark),
                    )
                })
                .child(div().min_w_0().truncate().child(label.clone()))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.run_menu_action(action.clone(), window, cx);
                }))
                .into_any_element()
        }
    }
}

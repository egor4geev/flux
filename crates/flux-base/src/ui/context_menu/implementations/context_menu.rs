use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Action, AnyElement, App, ClickEvent, Context, DismissEvent, ElementId, Entity, EventEmitter,
    FocusHandle, Focusable, MouseDownEvent, Pixels, Point, Render, ScrollHandle, SharedString,
    Window, anchored, canvas, div, point, px,
};

use crate::components::{self as ui, RADIUS_POPUP};
use crate::icons::{IconName, icon};
use crate::motion::{self, Appear, Leaving};
use crate::popup;
use crate::theme::Theme;
use crate::ui::context_menu::{
    Cancel, Confirm, ContextMenu, Item, MenuSlot, Open, SelectChild, SelectNext, SelectParent,
    SelectPrevious, ShownChild, Submenu, child_origin, has_marks, place, push_separator,
    set_danger, set_icon, step, to_run,
};

pub const MENU_MIN_WIDTH: f32 = 216.;

const ITEM_HEIGHT: f32 = 28.;

const ITEM_TEXT: f32 = 13.;

/// An item's icon, a switch's check mark.
const ITEM_ICON: f32 = 15.;

/// Inset of the items from the menu edge; item corner radius = menu corner radius − inset.
pub(in crate::ui::context_menu) const MENU_PADDING: f32 = 6.;

/// The pointer rests on an item with ▸ this long before its submenu opens…
const HOVER_OPEN_DELAY: Duration = Duration::from_millis(150);

/// …and this long on another item before an open submenu gives way: the pointer crosses items on
/// its way into the submenu.
const HOVER_SWITCH_DELAY: Duration = Duration::from_millis(300);

impl EventEmitter<DismissEvent> for ContextMenu {}

impl ContextMenu {
    /// An empty menu for whoever is currently in focus. Items: [`Self::entry`],
    /// [`Self::separator`], [`Self::submenu`].
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            title: None,
            items: Vec::new(),
            selected: None,
            enter_runs_first: false,
            open: None,
            shown_child: None,
            leaving_child: None,
            hovered: None,
            hover_task: None,
            geometry: Rc::default(),
            scroll: ScrollHandle::new(),
            child_scroll: ScrollHandle::new(),
            focus_handle: cx.focus_handle(),
            previous_focus: window.focused(cx),
        }
    }

    /// A title above the items.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// ↵ with nothing selected runs the first item: a menu whose first item is what it is mostly
    /// opened for.
    pub fn enter_runs_first(mut self) -> Self {
        self.enter_runs_first = true;
        self
    }

    pub fn entry(self, label: impl Into<SharedString>, action: impl Action) -> Self {
        self.entry_if(true, label, action)
    }

    /// An item that is visible but unavailable when `!enabled` (for example, "Paste" with nothing
    /// copied).
    pub fn entry_if(
        self,
        enabled: bool,
        label: impl Into<SharedString>,
        action: impl Action,
    ) -> Self {
        self.boxed_entry_if(enabled, label, Box::new(action))
    }

    /// [`Self::entry_if`] for an action chosen at run time.
    pub fn boxed_entry_if(
        mut self,
        enabled: bool,
        label: impl Into<SharedString>,
        action: Box<dyn Action>,
    ) -> Self {
        self.items.push(Item::Entry {
            label: label.into(),
            action,
            enabled,
            checked: None,
            icon: None,
            danger: false,
        });
        self
    }

    /// The icon of the entry added last. A menu with icons keeps a column for them, so the labels line up.
    pub fn icon(mut self, name: IconName) -> Self {
        set_icon(&mut self.items, name);
        self
    }

    /// The entry added last takes something away for good (Delete…): it is red.
    pub fn danger(mut self) -> Self {
        set_danger(&mut self.items);
        self
    }

    /// An entry with a leading icon and color.
    pub fn entry_with_icon(
        mut self,
        label: impl Into<SharedString>,
        glyph: IconName,
        color: gpui::Hsla,
        action: impl Action,
    ) -> Self {
        self.items.push(Item::Entry {
            label: label.into(),
            action: Box::new(action),
            enabled: true,
            checked: None,
            icon: Some((glyph, Some(color))),
            danger: false,
        });
        self
    }

    /// A switch: the label with a check mark while `checked` (the editor's Soft-Wrap).
    pub fn check_entry(
        mut self,
        label: impl Into<SharedString>,
        checked: bool,
        action: impl Action,
    ) -> Self {
        self.items.push(Item::Entry {
            label: label.into(),
            action: Box::new(action),
            enabled: true,
            checked: Some(checked),
            icon: None,
            danger: false,
        });
        self
    }

    /// A separator; not drawn at the start, at the end, or twice in a row.
    pub fn separator(mut self) -> Self {
        push_separator(&mut self.items);
        self
    }

    /// An item with ▸ and a child menu: `menu.submenu("Git", |git| git.entry(…).entry(…))`. A
    /// submenu without items is left out.
    pub fn submenu(
        self,
        label: impl Into<SharedString>,
        build: impl FnOnce(Submenu) -> Submenu,
    ) -> Self {
        self.submenu_inner(label, None, build)
    }

    /// Same as [`Self::submenu`], with a leading icon and color.
    pub fn submenu_with_icon(
        self,
        label: impl Into<SharedString>,
        glyph: IconName,
        color: gpui::Hsla,
        build: impl FnOnce(Submenu) -> Submenu,
    ) -> Self {
        self.submenu_inner(label, Some((glyph, Some(color))), build)
    }

    /// Same as [`Self::submenu`], with an icon as muted as the entries' ([`Self::icon`]).
    pub fn icon_submenu(
        self,
        label: impl Into<SharedString>,
        glyph: IconName,
        build: impl FnOnce(Submenu) -> Submenu,
    ) -> Self {
        self.submenu_inner(label, Some((glyph, None)), build)
    }

    fn submenu_inner(
        mut self,
        label: impl Into<SharedString>,
        icon: Option<(IconName, Option<gpui::Hsla>)>,
        build: impl FnOnce(Submenu) -> Submenu,
    ) -> Self {
        let mut items = build(Submenu::default()).items;
        if matches!(items.last(), Some(Item::Separator)) {
            items.pop();
        }
        if items.iter().any(|item| matches!(item, Item::Entry { .. })) {
            self.items.push(Item::Submenu {
                label: label.into(),
                items,
                icon,
            });
        }
        self
    }

    /// The menu over the window at the point `position` (window coordinates); near the window edge
    /// it is shifted inward, keeping the margin every popup keeps. It grows out of the point.
    pub fn overlay(menu: &Entity<Self>, position: Point<Pixels>) -> AnyElement {
        let view = Appear::pop((0., 0.)).apply_from(
            ("context-menu", menu.entity_id().as_u64()),
            position,
            div().child(menu.clone()),
        );
        place(position, view)
    }

    /// The height of a menu of `entries` plain entries (no separators, no title): an owner that
    /// opens it above a button places it by it.
    pub fn height_of(entries: usize) -> f32 {
        entries as f32 * ITEM_HEIGHT + 2. * MENU_PADDING + 2.
    }

    /// [`Self::overlay`] for an owner that draws it in every frame, open or not —
    /// `ContextMenu::slot("tree-menu", self.menu.as_ref().map(|open| (&open.menu, open.position)))`:
    /// the menu it dropped (closed, or replaced by another one) fades out toward its click, taking
    /// no input, while the owner has already let it go with its subscriptions.
    pub fn slot(
        id: impl Into<ElementId>,
        open: Option<(&Entity<Self>, Point<Pixels>)>,
    ) -> AnyElement {
        MenuSlot {
            id: id.into(),
            open: open.map(|(menu, position)| (menu.clone(), position)),
        }
        .into_any_element()
    }

    /// The items of the open submenu.
    fn child_items(&self) -> Option<&[Item]> {
        let open = self.open.as_ref()?;
        match self.items.get(open.index) {
            Some(Item::Submenu { items, .. }) => Some(items),
            _ => None,
        }
    }

    fn select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.step(true, cx);
    }

    fn select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.step(false, cx);
    }

    /// ↓ / ↑: within the submenu the keyboard went into, else within the menu (an open submenu
    /// closes).
    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.hover_task = None;
        if let Some(items) = self.child_items()
            && let Some(selected) = self.open.as_ref().and_then(|open| open.selected)
        {
            let next = step(items, Some(selected), forward);
            if let Some(next) = next {
                self.child_scroll.scroll_to_item(next);
            }
            if let Some(open) = &mut self.open {
                open.selected = next;
            }
        } else {
            self.open = None;
            self.selected = step(&self.items, self.selected, forward);
            if let Some(selected) = self.selected {
                self.scroll.scroll_to_item(selected);
            }
        }
        cx.notify();
    }

    /// →: into the submenu (it opens if it isn't).
    fn select_child(&mut self, _: &SelectChild, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &self.open
            && open.selected.is_some()
        {
            return;
        }
        let index = self.open.as_ref().map(|open| open.index).or(self.selected);
        if let Some(index) = index {
            self.open_submenu(index, true, cx);
        }
    }

    /// ←: the submenu closes; its item stays selected.
    fn select_parent(&mut self, _: &SelectParent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.open.take() {
            self.selected = Some(open.index);
            self.hover_task = None;
            cx.notify();
        }
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &self.open
            && let Some(child) = open.selected
        {
            let index = open.index;
            return self.run_child(index, child, window, cx);
        }
        if let Some(index) = to_run(&self.items, self.selected, self.enter_runs_first) {
            if matches!(self.items.get(index), Some(Item::Submenu { .. })) {
                return self.open_submenu(index, true, cx);
            }
            self.run(index, window, cx);
        }
    }

    /// Esc: an open submenu closes first, then the menu.
    fn cancel(&mut self, _: &Cancel, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.open.take() {
            self.selected = Some(open.index);
            cx.notify();
        } else {
            cx.emit(DismissEvent);
        }
    }

    /// Opens the submenu of the item at `index`; `select_first` — the keyboard goes into it.
    fn open_submenu(&mut self, index: usize, select_first: bool, cx: &mut Context<Self>) {
        let Some(Item::Submenu { items, .. }) = self.items.get(index) else {
            return;
        };
        let selected = select_first
            .then(|| items.iter().position(Item::selectable))
            .flatten();
        self.hover_task = None;
        self.selected = Some(index);
        self.open = Some(Open { index, selected });
        self.child_scroll = ScrollHandle::new();
        cx.notify();
    }

    /// The pointer came onto an item (`hovered`) or left it. An item with ▸ opens its submenu
    /// after a short rest; with a submenu open, another item takes over only after a longer one —
    /// the pointer may just be crossing it on the way into the submenu.
    fn hover_item(&mut self, index: usize, hovered: bool, cx: &mut Context<Self>) {
        if !hovered {
            if self.hovered == Some(index) {
                self.hovered = None;
            }
            return;
        }
        self.hovered = Some(index);
        if self.open.as_ref().is_some_and(|open| open.index == index) {
            self.hover_task = None;
            return;
        }
        let is_submenu = matches!(self.items.get(index), Some(Item::Submenu { .. }));
        let delay = if self.open.is_some() {
            HOVER_SWITCH_DELAY
        } else if is_submenu {
            HOVER_OPEN_DELAY
        } else {
            self.hover_task = None;
            return;
        };
        self.hover_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            this.update(cx, |this, cx| {
                if this.hovered != Some(index) {
                    return;
                }
                this.hover_task = None;
                if matches!(this.items.get(index), Some(Item::Submenu { .. })) {
                    this.open_submenu(index, false, cx);
                } else {
                    this.open = None;
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    /// The pointer reached the submenu: a switch it started on the way is called off.
    fn hover_child(&mut self, hovered: bool) {
        if hovered {
            self.hover_task = None;
            self.hovered = None;
        }
    }

    /// Executes the item: focus goes back, the action is dispatched to the same place, and the menu
    /// closes.
    fn run(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Item::Entry {
            action,
            enabled: true,
            ..
        }) = self.items.get(index)
        else {
            return;
        };
        let action = action.boxed_clone();
        self.dispatch(action, window, cx);
    }

    fn run_child(
        &mut self,
        index: usize,
        child: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(Item::Submenu { items, .. }) = self.items.get(index) else {
            return;
        };
        let Some(Item::Entry {
            action,
            enabled: true,
            ..
        }) = items.get(child)
        else {
            return;
        };
        let action = action.boxed_clone();
        self.dispatch(action, window, cx);
    }

    fn dispatch(&mut self, action: Box<dyn Action>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = &self.previous_focus {
            window.focus(focus);
        }
        cx.emit(DismissEvent);
        window.dispatch_action(action, cx);
    }

    /// The action's shortcut in the system's notation, in the key context of whoever opened the
    /// menu (without one, the window's own keys — [`ui::action_binding`]).
    fn keys_for(&self, action: &dyn Action, window: &Window, cx: &App) -> Option<SharedString> {
        let binding = match &self.previous_focus {
            Some(focus) => window
                .bindings_for_action_in(action, focus)
                .first()
                .cloned(),
            None => ui::action_binding(action, cx),
        };
        binding.map(|binding| ui::shortcut_label(&binding))
    }

    /// An entry in its row ([`item_row`]): the label and the shortcut. In a menu with switches or icons (`room`), the
    /// label has a column for them before it.
    fn render_entry(
        &self,
        row: gpui::Stateful<gpui::Div>,
        item: &Item,
        room: bool,
        window: &Window,
        cx: &App,
    ) -> gpui::Stateful<gpui::Div> {
        let Item::Entry {
            label,
            action,
            enabled,
            checked,
            icon: glyph,
            danger,
        } = item
        else {
            return row;
        };
        let ui = Theme::ui(cx);
        let mark = if *checked == Some(true) {
            let check = icon(IconName::Check, ui.accent_text).size(px(ITEM_ICON));
            Some(check.into_any_element())
        } else {
            let muted = if *danger { ui.error } else { ui.text_muted };
            glyph.map(|(name, color)| crate::icons::glyph(name, color.unwrap_or(muted), ITEM_ICON))
        };
        let mark = mark.map(|mark| div().when(!enabled, |mark| mark.opacity(0.5)).child(mark));
        let mark = mark.map(IntoElement::into_any_element);
        let keys = self.keys_for(action.as_ref(), window, cx);
        row.child(labeled(label, mark, room))
            .children(keys.map(|keys| ui::keys(&keys, ui).when(!enabled, |keys| keys.opacity(0.5))))
    }

    /// The rows of the submenu of item `index`, `selected` the row the keyboard is on; `live` —
    /// the open one, taking clicks, else one fading out (rows of its own, so the two never share
    /// an element's state).
    fn child_rows(
        &self,
        index: usize,
        selected: Option<usize>,
        live: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(Item::Submenu { items, .. }) = self.items.get(index) else {
            return Vec::new();
        };
        let ui = Theme::ui(cx);
        let last = items.len().saturating_sub(1);
        let room = has_marks(items);
        let id = if live {
            "context-submenu-item"
        } else {
            "context-submenu-leaving-item"
        };
        items
            .iter()
            .enumerate()
            .filter(|(child, item)| !(matches!(item, Item::Separator) && *child == last))
            .map(|(child, item)| match item {
                Item::Entry {
                    enabled, danger, ..
                } => self
                    .render_entry(
                        item_row((id, child), *enabled, *danger, selected == Some(child), cx),
                        item,
                        room,
                        window,
                        cx,
                    )
                    .when(live && *enabled, |row| {
                        row.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.run_child(index, child, window, cx)
                        }))
                    })
                    .into_any_element(),
                // One level: a submenu inside a submenu is not offered.
                Item::Separator | Item::Submenu { .. } => ui::divider(ui)
                    .flex_none()
                    .mx_1p5()
                    .my_1()
                    .into_any_element(),
            })
            .collect()
    }

    /// The panel of the submenu of item `index` with its rows ([`Self::child_rows`]).
    fn child_panel(
        &self,
        index: usize,
        selected: Option<usize>,
        live: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        popup::panel(Theme::ui(cx))
            .id(if live {
                "context-submenu"
            } else {
                "context-submenu-leaving"
            })
            .min_w(px(MENU_MIN_WIDTH))
            .p(px(MENU_PADDING))
            .child(
                scrolled_rows("context-submenu-rows", window)
                    .when(live, |rows| rows.track_scroll(&self.child_scroll))
                    .children(self.child_rows(index, selected, live, window, cx)),
            )
    }

    /// The open submenu, next to its item: to the right of the menu, or to its left when the
    /// window has no room there. The side needs its real width: the frame it opens it is laid out
    /// unseen, taking no input, to be measured; the next frame it grows out of its item's edge
    /// right where it stays (as it was, it was placed by a guessed width and moved, or even
    /// changed sides, a frame into its pop).
    fn render_child(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let open = self.open.as_ref()?;
        let (index, selected) = (open.index, open.selected);
        self.child_items()?;
        let geometry = self.geometry.clone();
        let panel = geometry.panel.get()?;
        let item = geometry.items.borrow().get(&index).copied()?;
        let width = match geometry.child.get() {
            Some((drawn, bounds)) if drawn == index => Some(bounds.size.width),
            _ => None,
        };
        let recorded = geometry.clone();
        let view = self
            .child_panel(index, selected, true, window, cx)
            .occlude()
            .on_hover(cx.listener(|this, hovered: &bool, _, _| this.hover_child(*hovered)))
            .child(
                canvas(
                    move |bounds, _, _| recorded.child.set(Some((index, bounds))),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            );
        let place = anchored().snap_to_window_with_margin(px(popup::WINDOW_MARGIN));
        let Some(width) = width else {
            // Measured this frame, shown the next.
            window.request_animation_frame();
            return Some(
                place
                    .position(point(panel.right(), item.top()))
                    .child(motion::inert(view.invisible()))
                    .into_any_element(),
            );
        };
        let origin = child_origin(panel, item, width, window.viewport_size().width);
        // It grows out of its item's edge: the menu's right edge, or its left one when the window
        // sent the child to the left.
        let edge = if origin.x >= panel.right() {
            panel.right()
        } else {
            panel.left()
        };
        let anchor = point(edge, item.center().y);
        self.shown_child = Some(ShownChild {
            index,
            selected,
            origin,
            anchor,
        });
        Some(
            place
                .position(origin)
                .child(Appear::pop((0., 0.)).apply_from(
                    ("context-submenu-pop", index),
                    anchor,
                    view,
                ))
                .into_any_element(),
        )
    }

    /// The submenu that closed (or gave way to another one), fading out toward the edge it grew
    /// out of, taking no input.
    fn render_leaving_child(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let open = self.open.as_ref().map(|open| open.index);
        if let Some(shown) = self.shown_child.take_if(|shown| Some(shown.index) != open) {
            self.leaving_child = motion::enabled().then(|| Leaving::new(shown));
        }
        if self.leaving_child.as_ref().is_some_and(Leaving::done) {
            self.leaving_child = None;
        }
        let leaving = self.leaving_child.as_ref()?;
        let (shown, progress) = (leaving.value, leaving.progress(window));
        let view = self.child_panel(shown.index, shown.selected, false, window, cx);
        Some(
            anchored()
                .position(shown.origin)
                .snap_to_window_with_margin(px(popup::WINDOW_MARGIN))
                .child(motion::inert(motion::leaving_from(
                    view,
                    progress,
                    shown.anchor,
                )))
                .into_any_element(),
        )
    }
}

/// The row of an item: highlighted when selected (the keyboard, an open submenu), else under the
/// pointer.
fn item_row(
    id: (&'static str, usize),
    enabled: bool,
    danger: bool,
    selected: bool,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let ui = Theme::ui(cx);
    let (quiet, lit) = if danger {
        (ui.error, ui.error)
    } else {
        (ui.text_soft, ui.foreground)
    };
    div()
        .id(id)
        .relative()
        .flex_none()
        .h(px(ITEM_HEIGHT))
        .px_2p5()
        .flex()
        .items_center()
        .justify_between()
        .gap_6()
        .rounded(px(RADIUS_POPUP - MENU_PADDING))
        .whitespace_nowrap()
        .text_size(px(ITEM_TEXT))
        .text_color(if enabled && selected {
            lit
        } else if enabled {
            quiet
        } else {
            ui.text_disabled
        })
        .when(enabled && selected, |item| item.bg(ui.pressed))
        .when(enabled && !selected, |item| {
            item.hover(|style| style.bg(ui.pressed).text_color(lit))
        })
        .when(enabled, |item| item.cursor_pointer())
}

/// The column of a menu's rows: a menu taller than the window (a low window, a large scale) scrolls in it.
fn scrolled_rows(id: &'static str, window: &Window) -> gpui::Stateful<gpui::Div> {
    let around = 2. * (popup::WINDOW_MARGIN + MENU_PADDING + 1.);
    let room = (window.viewport_size().height - px(around)).max(px(2. * ITEM_HEIGHT));
    div()
        .id(id)
        .max_h(room)
        .overflow_y_scroll()
        .flex()
        .flex_col()
}

/// An item's label after its `mark` (an icon, a switch's check); `room` — the menu has marks, and the labels line up.
fn labeled(label: &SharedString, mark: Option<AnyElement>, room: bool) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(9.))
        .when(room, |line| {
            line.child(div().flex_none().w(px(ITEM_ICON)).children(mark))
        })
        .child(label.clone())
}

fn submenu_mark(
    glyph: Option<(IconName, Option<gpui::Hsla>)>,
    ui: crate::theme::UiColors,
) -> Option<AnyElement> {
    glyph.map(|(name, color)| crate::icons::glyph(name, color.unwrap_or(ui.text_muted), ITEM_ICON))
}

impl Focusable for ContextMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ContextMenu {
    /// The rows; a separator with nothing after it is left out.
    fn render_items(&self, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let ui = Theme::ui(cx);
        let last = self.items.len().saturating_sub(1);
        let open = self.open.as_ref().map(|open| open.index);
        let room = has_marks(&self.items);
        self.items
            .iter()
            .enumerate()
            .filter(|(index, item)| !(matches!(item, Item::Separator) && *index == last))
            .map(|(index, item)| match item {
                Item::Separator => ui::divider(ui)
                    .flex_none()
                    .mx_1p5()
                    .my_1()
                    .into_any_element(),
                Item::Entry {
                    enabled, danger, ..
                } => self
                    .render_entry(
                        item_row(
                            ("context-item", index),
                            *enabled,
                            *danger,
                            self.selected == Some(index),
                            cx,
                        ),
                        item,
                        room,
                        window,
                        cx,
                    )
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        this.hover_item(index, *hovered, cx)
                    }))
                    .when(*enabled, |item| {
                        item.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.run(index, window, cx)
                        }))
                    })
                    .into_any_element(),
                Item::Submenu {
                    label, icon: glyph, ..
                } => {
                    let recorded = self.geometry.clone();
                    let highlighted = open == Some(index) || self.selected == Some(index);
                    item_row(("context-item", index), true, false, highlighted, cx)
                        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                            this.hover_item(index, *hovered, cx)
                        }))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            if this.open.as_ref().is_none_or(|open| open.index != index) {
                                this.open_submenu(index, false, cx);
                            }
                        }))
                        .child(
                            canvas(
                                move |bounds, _, _| {
                                    recorded.items.borrow_mut().insert(index, bounds);
                                },
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .size_full(),
                        )
                        .child(labeled(label, submenu_mark(*glyph, ui), room))
                        .child(icon(IconName::ChevronRight, ui.dim).size(px(12.)))
                        .into_any_element()
                }
            })
            .collect()
    }
}

impl Render for ContextMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let items = self.render_items(window, cx);
        let recorded = self.geometry.clone();
        let leaving_child = self.render_leaving_child(window, cx);
        let child = self.render_child(window, cx);
        if child.is_none() {
            self.geometry.child.set(None);
        }
        let geometry = self.geometry.clone();
        div()
            .child(
                popup::panel(ui)
                    .key_context("ContextMenu")
                    .track_focus(&self.focus_handle)
                    .occlude()
                    .min_w(px(MENU_MIN_WIDTH))
                    .p(px(MENU_PADDING))
                    .flex()
                    .flex_col()
                    .on_action(cx.listener(Self::select_next))
                    .on_action(cx.listener(Self::select_previous))
                    .on_action(cx.listener(Self::select_child))
                    .on_action(cx.listener(Self::select_parent))
                    .on_action(cx.listener(Self::confirm))
                    .on_action(cx.listener(Self::cancel))
                    .on_mouse_down_out(cx.listener(move |_, event: &MouseDownEvent, _, cx| {
                        // A click in the open submenu is a click in the menu.
                        let in_child = geometry
                            .child
                            .get()
                            .is_some_and(|(_, bounds)| bounds.contains(&event.position));
                        if !in_child {
                            cx.emit(DismissEvent);
                        }
                    }))
                    .child(
                        canvas(
                            move |bounds, _, _| recorded.panel.set(Some(bounds)),
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .children(self.title.clone().map(|title| {
                        div()
                            .px_2p5()
                            .pt_1()
                            .pb_1p5()
                            .child(ui::section_label(title, ui))
                    }))
                    .child(
                        scrolled_rows("context-menu-rows", window)
                            .track_scroll(&self.scroll)
                            .children(items),
                    ),
            )
            .children(leaving_child)
            .children(child)
    }
}

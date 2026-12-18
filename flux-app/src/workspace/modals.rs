use gpui::{
    AnyElement, AnyView, Context, Corner, DismissEvent, Entity, FocusHandle, Focusable,
    ManagedView, Pixels, Point, Subscription, Window, anchored, deferred, div, prelude::*, px,
    relative,
};

use super::Workspace;
use crate::base::components::{self as ui, GAP, STATUS_BAR_HEIGHT, TITLE_BAR_HEIGHT};
use crate::base::find_bar::FindBar;
use crate::base::motion::TransitionExt;
use crate::base::theme::{Theme, UiColors};
use crate::plugins;
use crate::search::project_search::{ProjectSearch, ProjectSearchEvent};

/// Offset of the overlay window (palette, file search) from the top of the window.
const MODAL_TOP: f32 = TITLE_BAR_HEIGHT + 32.;

/// Project search is an overlay window: its share of the window width, and the upper limit.
const SEARCH_WIDTH: f32 = 0.84;
const SEARCH_MAX_WIDTH: f32 = 1080.;

/// Overlay window. It closes by itself (`DismissEvent`: Esc, making a choice) or when the same
/// window is invoked again; focus returns to where it was before opening. How else it goes depends
/// on its [`ModalKind`].
pub(super) struct Modal {
    pub(super) view: AnyView,
    pub(super) kind: ModalKind,
    focus_handle: FocusHandle,
    previous_focus: Option<FocusHandle>,
    /// Shown at this window point (rename, under its symbol) instead of the top center.
    pub(super) anchor: Option<Point<Pixels>>,
    /// The overlay's corner at `anchor`: its top left (under a symbol) or its bottom left (above
    /// a status bar item, part 10.3).
    anchor_corner: Corner,
    _subscriptions: Vec<Subscription>,
}

/// The two kinds of overlay windows (wiki: "Design System", popups).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModalKind {
    /// A light popup — a search list (palette, file search), a quick list or a menu (⌃V, branches,
    /// usages), an inline field (rename): a click outside closes it, and so does focus leaving it
    /// (for example, ⌘N opened a tab).
    Popup,
    /// A dialog with data entered or chosen (Push, New Branch, Settings): modal, as in JetBrains
    /// IDEs. The window behind it doesn't take clicks, a click outside doesn't close it, and
    /// shortcuts don't replace it with a popup; focus leaving it (a question on top of it) doesn't
    /// close it either.
    Dialog,
    /// A viewer over the whole window under the title bar, on a veil of its own: the picture popup
    /// (`image_popup`). It closes as a popup does, except that a click beside its picture is its
    /// own to handle; the title bar stays live, as under a dialog.
    Viewer,
}

impl Workspace {
    // --- Overlay windows ---

    /// Opens the overlay window `V`; if it is already open, closes it. Any other open window is
    /// replaced. `build` is called before focus is moved: inside it, `window.focused` is whatever
    /// had focus before (the command palette needs this to collect the actions available to it).
    pub fn toggle_modal<V: ManagedView>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) {
        self.open_modal(ModalKind::Popup, window, cx, build)
    }

    /// [`Self::toggle_modal`] for a dialog ([`ModalKind::Dialog`]): modal to the window, centered
    /// under the title bar.
    pub fn toggle_dialog<V: ManagedView>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) {
        self.open_modal(ModalKind::Dialog, window, cx, build)
    }

    /// [`Self::toggle_modal`] for a viewer ([`ModalKind::Viewer`]): over the whole window.
    pub(crate) fn toggle_viewer<V: ManagedView>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) {
        self.open_modal(ModalKind::Viewer, window, cx, build)
    }

    fn open_modal<V: ManagedView>(
        &mut self,
        kind: ModalKind,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) {
        if let Some(modal) = &self.modal
            && modal.view.clone().downcast::<V>().is_ok()
        {
            return self.dismiss_modal(window, cx);
        }
        // Behind a dialog, the window's shortcuts don't open popups (as behind a modal dialog of
        // JetBrains IDEs); a dialog may give way to the next dialog of a flow. A viewer opens over
        // the dialog: its pictures (a plugin's gallery in it).
        if kind != ModalKind::Dialog && self.dialog_open() {
            if kind == ModalKind::Viewer {
                self.open_over(kind, window, cx, build);
            }
            return;
        }
        // Project search is also an overlay window: it gives way without restoring focus.
        if self.project_search.read(cx).is_open() {
            self.project_search.update(cx, |search, cx| search.hide(cx));
            if self
                .project_search
                .focus_handle(cx)
                .contains_focused(window, cx)
            {
                self.focus_active(window, cx);
            }
        }
        if let Some(over) = self.over.take() {
            self.leave_over(over, cx);
        }
        let previous_focus = match self.modal.take() {
            Some(modal) => {
                let previous_focus = modal.previous_focus.clone();
                self.leave(modal, cx);
                previous_focus
            }
            None => window.focused(cx),
        };
        let view = cx.new(|cx| build(window, cx));
        let focus_handle = view.focus_handle(cx);
        let mut subscriptions =
            vec![
                cx.subscribe_in(&view, window, |this, _, _: &DismissEvent, window, cx| {
                    this.dismiss_modal(window, cx)
                }),
            ];
        if kind != ModalKind::Dialog {
            subscriptions.push(
                cx.on_focus_out(&focus_handle, window, |this, _, window, cx| {
                    this.dismiss_modal(window, cx)
                }),
            );
        }
        window.focus(&focus_handle);
        self.modal = Some(Modal {
            view: view.into(),
            kind,
            focus_handle,
            previous_focus,
            anchor: None,
            anchor_corner: Corner::TopLeft,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    /// A dialog ([`ModalKind::Dialog`]) is open: the window behind it waits.
    pub(crate) fn dialog_open(&self) -> bool {
        self.modal
            .as_ref()
            .is_some_and(|modal| modal.kind == ModalKind::Dialog)
    }

    /// The open overlay window is a `V` (the launchpad highlights the gear for Settings).
    pub(crate) fn modal_is<V: 'static>(&self) -> bool {
        self.modal
            .as_ref()
            .is_some_and(|modal| modal.view.clone().downcast::<V>().is_ok())
    }

    /// Shows the open overlay window at a window point instead of the top center: a popover at the
    /// text it is about (rename). It stays within the window.
    pub fn anchor_modal(&mut self, anchor: Point<Pixels>) {
        self.anchor_modal_at(anchor, Corner::TopLeft);
    }

    /// [`Self::anchor_modal`] with the overlay's `corner` at the point: `BottomLeft` opens it
    /// above a status bar item, as JetBrains' status bar popups (part 10.3).
    pub(crate) fn anchor_modal_at(&mut self, anchor: Point<Pixels>, corner: Corner) {
        if let Some(modal) = &mut self.modal {
            modal.anchor = Some(anchor);
            modal.anchor_corner = corner;
        }
    }

    /// The open overlay window, when it is a `V` (a plugin's picker getting new items, part
    /// 10.3).
    pub(crate) fn modal_view<V: 'static>(&self) -> Option<Entity<V>> {
        self.modal
            .as_ref()
            .and_then(|modal| modal.view.clone().downcast::<V>().ok())
    }

    /// Closes the overlay window. Focus returns to its previous place only if it was inside the
    /// window: on a click outside, focus has already moved to wherever was clicked.
    pub fn dismiss_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_over(window, cx);
        let Some(modal) = self.modal.take() else {
            return;
        };
        if modal.focus_handle.contains_focused(window, cx) || window.focused(cx).is_none() {
            match modal.previous_focus.clone() {
                Some(previous) => window.focus(&previous),
                None => self.focus_active(window, cx),
            }
        }
        self.leave(modal, cx);
        // A plugin's question that waited for the overlay window comes now.
        cx.defer_in(window, |this, window, cx| {
            plugins::ask_pending(this, window, cx)
        });
        cx.notify();
    }

    /// A plugin's form or text question can be shown now: no overlay window is open, or Settings
    /// are and nothing is over them yet — the plugin's own page asked (Other Ways to sign in, an
    /// organization's ID). Otherwise it waits ([`plugins::ask_pending`]).
    pub(crate) fn can_ask_plugin_question(&self) -> bool {
        self.modal.is_none() || (crate::frame::settings_view::is_open(self) && self.over.is_none())
    }

    /// Opens a plugin's dialog: over Settings when they are open ([`Self::over`]), as the overlay
    /// window otherwise.
    pub(crate) fn open_plugin_dialog<V: ManagedView>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) {
        if !crate::frame::settings_view::is_open(self) {
            return self.toggle_dialog(window, cx, build);
        }
        self.open_over(ModalKind::Dialog, window, cx, build);
    }

    /// Opens `V` over the overlay window that is open ([`Self::over`]): a dialog over Settings, a
    /// viewer over a dialog.
    fn open_over<V: ManagedView>(
        &mut self,
        kind: ModalKind,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) {
        if let Some(over) = self.over.take() {
            self.leave_over(over, cx);
        }
        let previous_focus = window.focused(cx);
        let view = cx.new(|cx| build(window, cx));
        let focus_handle = view.focus_handle(cx);
        let subscriptions =
            vec![
                cx.subscribe_in(&view, window, |this, _, _: &DismissEvent, window, cx| {
                    this.dismiss_over(window, cx)
                }),
            ];
        window.focus(&focus_handle);
        self.over = Some(Modal {
            view: view.into(),
            kind,
            focus_handle,
            previous_focus,
            anchor: None,
            anchor_corner: Corner::TopLeft,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    /// The window over the overlay window, when it is a `V`: a plugin's dialog over Settings (API
    /// 0.5), the media viewer over a dialog.
    pub(crate) fn over_view<V: 'static>(&self) -> Option<Entity<V>> {
        self.over
            .as_ref()
            .and_then(|over| over.view.clone().downcast::<V>().ok())
    }

    /// Closes the dialog over Settings: they get the focus back, and a plugin's question that
    /// waited comes next.
    pub(crate) fn dismiss_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(over) = self.over.take() else {
            return;
        };
        if over.focus_handle.contains_focused(window, cx) || window.focused(cx).is_none() {
            let back = over
                .previous_focus
                .clone()
                .or_else(|| self.modal.as_ref().map(|modal| modal.focus_handle.clone()));
            match back {
                Some(back) => window.focus(&back),
                None => self.focus_active(window, cx),
            }
        }
        self.leave_over(over, cx);
        cx.defer_in(window, |this, window, cx| {
            plugins::ask_pending(this, window, cx)
        });
        cx.notify();
    }

    /// [`Self::leave`] for the dialog over Settings.
    fn leave_over(&mut self, mut over: Modal, cx: &mut Context<Self>) {
        over._subscriptions.clear();
        self.closed(&over, cx);
        self.leaving_over =
            crate::base::motion::enabled().then(|| crate::base::motion::Leaving::new(over));
    }

    /// A closed overlay window fades out (`crate::base::motion`): drawn without input — its
    /// subscriptions go now, so it can't close the next one — until its exit ends.
    fn leave(&mut self, mut modal: Modal, cx: &mut Context<Self>) {
        modal._subscriptions.clear();
        self.closed(&modal, cx);
        self.leaving_modal =
            crate::base::motion::enabled().then(|| crate::base::motion::Leaving::new(modal));
    }

    /// An overlay window has just closed, however it went: the plugins hear that their windows
    /// in it are out of sight — a plugin's dialog, the blocks of a plugin's Settings page (API
    /// 0.5).
    fn closed(&mut self, modal: &Modal, cx: &mut Context<Self>) {
        if let Ok(dialog) = modal
            .view
            .clone()
            .downcast::<crate::plugins::dialog::PluginDialog>()
        {
            dialog.update(cx, |dialog, cx| dialog.closed(cx));
        }
        if let Ok(settings) = modal
            .view
            .clone()
            .downcast::<crate::frame::settings_view::SettingsView>()
        {
            settings.update(cx, |settings, cx| settings.closed(cx));
        }
    }

    pub(super) fn render_modal(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let ui = Theme::ui(cx);
        if self
            .leaving_modal
            .as_ref()
            .is_some_and(|leaving| leaving.done())
        {
            self.leaving_modal = None;
        }
        let mut layers = self.render_modal_backdrops(ui);
        if let Some(leaving) = &self.leaving_modal {
            let progress = leaving.progress(window);
            let modal = &leaving.value;
            let view = div()
                .id(("modal-leaving", modal.view.entity_id().as_u64()))
                .when(modal.kind == ModalKind::Viewer, |view| view.size_full())
                .child(modal.view.clone());
            // It shrinks toward where it came from. Inert inside the placement: an anchored
            // popup is deferred, prepainted after (and outside) whatever is around it.
            let view = match modal.anchor {
                Some(anchor) => crate::base::motion::leaving_from(view, progress, anchor),
                None => {
                    crate::base::motion::leaving_style(view, progress, Self::modal_origin(modal))
                        .into_any_element()
                }
            };
            layers.push(Self::place_modal(modal, crate::base::motion::inert(view)));
        }
        if let Some(modal) = &self.modal {
            // The popup takes the mouse: a click on its row must not reach what lies under it (a
            // plugin's board tab, a tree) — that would take the focus and close the popup before
            // the click's mouse-up chose the row.
            let view = div()
                .occlude()
                .when(modal.kind == ModalKind::Viewer, |view| view.size_full())
                .when(modal.kind == ModalKind::Popup, |view| {
                    view.on_mouse_down_out(
                        cx.listener(|this, _, window, cx| this.dismiss_modal(window, cx)),
                    )
                })
                .child(modal.view.clone());
            // It grows out of where it was called: its anchor point (wherever the window's edges
            // moved it), or the top middle of the window.
            let id = ("modal", modal.view.entity_id().as_u64());
            let view = match modal.anchor {
                Some(anchor) => crate::base::motion::Appear::pop(Self::modal_origin(modal))
                    .apply_from(id, anchor, view),
                None => crate::base::motion::Appear::dialog().apply(id, view),
            };
            layers.push(Self::place_modal(modal, view));
        }
        layers.extend(self.render_over(ui, window));
        layers
    }

    /// The backdrop under dialogs and the veil under a viewer, each its own layer, fading in and
    /// out with the overlay windows over them.
    fn render_modal_backdrops(&self, ui: UiColors) -> Vec<AnyElement> {
        let mut layers = Vec::new();
        // The backdrop under dialogs, its own layer: it fades in under the first dialog, stays
        // while one dialog gives way to the next, and fades out after the last.
        let dialog = self
            .modal
            .as_ref()
            .is_some_and(|modal| modal.kind == ModalKind::Dialog);
        let dialog_leaving = self
            .leaving_modal
            .as_ref()
            .is_some_and(|leaving| leaving.value.kind == ModalKind::Dialog);
        if dialog || dialog_leaving {
            let target = if dialog { 1. } else { 0. };
            let backdrop = ui::modal_backdrop(ui)
                .id("dialog-backdrop")
                .absolute()
                .top(px(TITLE_BAR_HEIGHT))
                .bottom_0()
                .left_0()
                .right_0()
                .with_transition_from(
                    "dialog-backdrop-fade",
                    0.,
                    target,
                    crate::base::motion::FADE,
                    |backdrop, opacity| backdrop.opacity(opacity),
                );
            layers.push(if dialog {
                backdrop.into_any_element()
            } else {
                crate::base::motion::inert(backdrop).into_any_element()
            });
        }
        // The veil under a viewer, the same way: deeper than a dialog's backdrop.
        let viewer = self
            .modal
            .as_ref()
            .is_some_and(|modal| modal.kind == ModalKind::Viewer);
        let viewer_leaving = self
            .leaving_modal
            .as_ref()
            .is_some_and(|leaving| leaving.value.kind == ModalKind::Viewer);
        if viewer || viewer_leaving {
            let veil = crate::media::image_popup::veil(ui)
                .id("viewer-veil")
                .absolute()
                .top(px(TITLE_BAR_HEIGHT))
                .bottom_0()
                .left_0()
                .right_0()
                .with_transition_from(
                    "viewer-veil-fade",
                    0.,
                    if viewer { 1. } else { 0. },
                    crate::base::motion::FADE,
                    |veil, opacity| veil.opacity(opacity),
                );
            layers.push(if viewer {
                veil.into_any_element()
            } else {
                crate::base::motion::inert(veil).into_any_element()
            });
        }
        layers
    }

    /// The dialog over Settings ([`Self::over`]) and its backdrop, which dims Settings and takes
    /// their clicks while it is open.
    pub(super) fn render_over(&mut self, ui: UiColors, window: &mut Window) -> Vec<AnyElement> {
        if self
            .leaving_over
            .as_ref()
            .is_some_and(|leaving| leaving.done())
        {
            self.leaving_over = None;
        }
        let mut layers = Vec::new();
        if self.over.is_none() && self.leaving_over.is_none() {
            return layers;
        }
        let open = self.over.is_some();
        // A viewer's veil is deeper than a dialog's backdrop.
        let viewer = self
            .over
            .as_ref()
            .or(self.leaving_over.as_ref().map(|leaving| &leaving.value))
            .is_some_and(|over| over.kind == ModalKind::Viewer);
        let backdrop = match viewer {
            true => crate::media::image_popup::veil(ui),
            false => ui::modal_backdrop(ui),
        };
        let backdrop = backdrop
            .id("over-backdrop")
            .absolute()
            .top(px(TITLE_BAR_HEIGHT))
            .bottom_0()
            .left_0()
            .right_0()
            .with_transition_from(
                "over-backdrop-fade",
                0.,
                if open { 1. } else { 0. },
                crate::base::motion::FADE,
                |backdrop, opacity| backdrop.opacity(opacity),
            );
        layers.push(if open {
            backdrop.into_any_element()
        } else {
            crate::base::motion::inert(backdrop).into_any_element()
        });
        if let Some(leaving) = &self.leaving_over {
            let progress = leaving.progress(window);
            let over = &leaving.value;
            let view = div()
                .id(("over-leaving", over.view.entity_id().as_u64()))
                .when(over.kind == ModalKind::Viewer, |view| view.size_full())
                .child(over.view.clone());
            let view = crate::base::motion::leaving_style(view, progress, Self::modal_origin(over));
            layers.push(Self::place_modal(over, crate::base::motion::inert(view)));
        }
        if let Some(over) = &self.over {
            let view = div()
                .occlude()
                .when(over.kind == ModalKind::Viewer, |view| view.size_full())
                .child(over.view.clone());
            let view = crate::base::motion::Appear::dialog()
                .apply(("over", over.view.entity_id().as_u64()), view);
            layers.push(Self::place_modal(over, view));
        }
        layers
    }

    /// The point an overlay window grows out of and shrinks toward, as fractions of its size: the
    /// corner at its anchor, else its top middle.
    pub(super) fn modal_origin(modal: &Modal) -> (f32, f32) {
        match (modal.anchor, modal.anchor_corner) {
            (None, _) => (0.5, 0.),
            (Some(_), Corner::TopLeft) => (0., 0.),
            (Some(_), Corner::TopRight) => (1., 0.),
            (Some(_), Corner::BottomLeft) => (0., 1.),
            (Some(_), Corner::BottomRight) => (1., 1.),
        }
    }

    /// An overlay window's place: a dialog under the title bar in the middle (over the backdrop),
    /// a viewer over everything under the title bar, a popup at its anchor or under the title bar.
    pub(super) fn place_modal(modal: &Modal, view: impl IntoElement) -> AnyElement {
        if modal.kind == ModalKind::Viewer {
            return div()
                .absolute()
                .top(px(TITLE_BAR_HEIGHT))
                .bottom_0()
                .left_0()
                .right_0()
                .child(view)
                .into_any_element();
        }
        if modal.kind == ModalKind::Dialog {
            return div()
                .absolute()
                .top(px(TITLE_BAR_HEIGHT))
                .bottom_0()
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .pt(px(MODAL_TOP - TITLE_BAR_HEIGHT))
                .child(view)
                .into_any_element();
        }
        match modal.anchor {
            Some(anchor) => deferred(
                anchored()
                    .anchor(modal.anchor_corner)
                    .position(anchor)
                    .snap_to_window_with_margin(px(ui::GAP))
                    .child(view),
            )
            .with_priority(1)
            .into_any_element(),
            None => div()
                .absolute()
                .top(px(MODAL_TOP))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(view)
                .into_any_element(),
        }
    }

    /// Project search is a window over the islands; a click outside closes it.
    /// Closed, it fades out a moment, taking no input.
    pub(super) fn render_project_search(
        &self,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let search = self.project_search.read(cx).present(
            div()
                .w(relative(SEARCH_WIDTH))
                .max_w(px(SEARCH_MAX_WIDTH))
                .h_full()
                .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                    if this.project_search.read(cx).is_open() {
                        this.hide_project_search(window, cx)
                    }
                }))
                .child(self.project_search.clone()),
        )?;
        Some(
            div()
                .absolute()
                .top(px(TITLE_BAR_HEIGHT + GAP))
                .bottom(px(STATUS_BAR_HEIGHT + GAP))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(search),
        )
    }

    /// Hides project search (on a click outside): focus returns to the editor only if it was still
    /// in the search; otherwise it is already wherever was clicked.
    fn hide_project_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let inside = self
            .project_search
            .focus_handle(cx)
            .contains_focused(window, cx);
        self.project_search.update(cx, |search, cx| search.hide(cx));
        if inside || window.focused(cx).is_none() {
            self.focus_active(window, cx);
        }
    }

    /// The find bar and project search redraw the window; a search result opens its file.
    pub(super) fn search_subscriptions(
        find_bar: &Entity<FindBar>,
        project_search: &Entity<ProjectSearch>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        vec![
            cx.observe(find_bar, |_, _, cx| cx.notify()),
            cx.observe(project_search, |_, _, cx| cx.notify()),
            cx.subscribe_in(
                project_search,
                window,
                |this, _, event, window, cx| match event {
                    ProjectSearchEvent::Open { location, focus } => {
                        this.open_location(location.clone(), *focus, window, cx)
                    }
                    ProjectSearchEvent::OpenFile(path) => {
                        this.open_file(path.clone(), true, window, cx)
                    }
                    ProjectSearchEvent::FocusEditor => this.focus_active(window, cx),
                },
            ),
        ]
    }
}

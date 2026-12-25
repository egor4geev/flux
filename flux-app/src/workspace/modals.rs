use std::any::TypeId;
use std::path::PathBuf;
use std::rc::Rc;

use flux_agent::EntryId;
use gpui::{
    AnyElement, App, Context, Corner, DismissEvent, Div, ElementId, Entity, Focusable, ManagedView,
    MouseDownEvent, Pixels, Point, Subscription, Window, anchored, deferred, div, prelude::*, px,
};

use super::Workspace;
use super::enums::modal_kind::ModalKind;
use super::structs::modal::Modal;
use crate::agents::chat::AgentChat;
use crate::base::components::{self as ui, TITLE_BAR_HEIGHT};
use crate::base::motion::{Leaving, TransitionExt};
use crate::base::theme::{Theme, UiColors};
use crate::editor::find_bar::FindBar;
use crate::editor::merge_view::MergeView;
use crate::git::commit_window::CommitWindow;
use crate::git::compare_dialog::CompareDialog;
use crate::git::window::LogWindow;
use crate::plugins::dialog::PluginDialog;
use crate::search::project_search::{ProjectSearch, ProjectSearchEvent};
use crate::search::recent_files;

/// Offset of a popup (the palette, the file finder, Quick Switch) from the top of the window: a
/// share of its height, within the limits — under the title bar, and not too low in a tall window.
const POPUP_TOP_SHARE: f32 = 0.13;
const POPUP_TOP_MAX: f32 = 120.;
const POPUP_TOP_MIN: f32 = TITLE_BAR_HEIGHT + 4.;

/// Closes an overlay window: a click beside a popup.
type Dismiss = dyn Fn(&MouseDownEvent, &mut Window, &mut App);

/// How far from the top a popup opens in a window `height` high.
fn popup_top(height: f32) -> f32 {
    (height * POPUP_TOP_SHARE).clamp(POPUP_TOP_MIN, POPUP_TOP_MAX)
}

/// `V` is one of the big windows ([`Workspace::big_window_open`]): they take each other's place.
fn is_big_window<V: 'static>() -> bool {
    let window = TypeId::of::<V>();
    [
        TypeId::of::<LogWindow>(),
        TypeId::of::<CompareDialog>(),
        TypeId::of::<CommitWindow>(),
        TypeId::of::<MergeView>(),
    ]
    .contains(&window)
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

    /// [`Self::toggle_modal`] for a dialog ([`ModalKind::Dialog`]): modal to the window, in the middle of it.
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

    /// "Review" of a chat's turn: the window with the agent's changes.
    pub(super) fn open_turn_review(
        &mut self,
        chat: &Entity<AgentChat>,
        turn: EntryId,
        path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chat = chat.clone();
        self.toggle_dialog(window, cx, move |window, cx| {
            AgentChat::turn_review(&chat, turn, path, window, cx)
        });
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
        // A dialog asked for in a big window (a new branch from the log, a stash from "Changes") opens
        // over it: the window with its selection is still there after the answer.
        if kind == ModalKind::Dialog && self.big_window_open() && !is_big_window::<V>() {
            return self.open_over(kind, window, cx, build);
        }
        // Another big window would take the merge with it.
        if kind == ModalKind::Dialog && self.merge_stays(window, cx) {
            return;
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
        // Project search is also an overlay window: it gives way, and the next window opens from
        // where it was opened.
        if self.project_search.read(cx).is_open() {
            self.hide_project_search(window, cx);
        }
        if let Some(over) = self.over.take() {
            self.leave_over(over, cx);
        }
        let previous_focus = match self.modal.take() {
            Some(modal) => {
                let previous_focus = modal.previous_focus.clone();
                // The next window is built from the place the first was opened from: the palette
                // collects the actions of that place, not of the window it replaces.
                if let Some(previous) = &previous_focus {
                    window.focus(previous);
                }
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

    /// A big window over the workspace is open: the log, a comparison, "Changes", the merge tool.
    fn big_window_open(&self) -> bool {
        self.modal_is::<LogWindow>()
            || self.modal_is::<CompareDialog>()
            || self.modal_is::<CommitWindow>()
            || self.modal_is::<MergeView>()
    }

    /// Closes the big window, if one is open: what comes next is under it.
    pub(super) fn dismiss_big_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.big_window_open() && !self.merge_stays(window, cx) {
            self.dismiss_modal(window, cx);
        }
    }

    /// Shows the open overlay window at a window point instead of the top center: a popover at the
    /// text it is about (rename). It stays within the window.
    pub fn anchor_modal(&mut self, anchor: Point<Pixels>) {
        self.anchor_modal_at(anchor, Corner::TopLeft);
    }

    /// [`Self::anchor_modal`] with the overlay's `corner` at the point: `BottomLeft` opens it
    /// above a status bar item, as JetBrains' status bar popups (part 10.3). A popup over a dialog
    /// ([`Self::open_plugin_popup`]) is the one to place, when there is one.
    pub(crate) fn anchor_modal_at(&mut self, anchor: Point<Pixels>, corner: Corner) {
        let over = self
            .over
            .as_mut()
            .filter(|over| over.kind == ModalKind::Popup);
        if let Some(modal) = over.or(self.modal.as_mut()) {
            modal.anchor = Some(anchor);
            modal.anchor_corner = corner;
        }
    }

    /// The open overlay window, when it is a `V`: the plugins' dialog in it.
    pub(crate) fn modal_view<V: 'static>(&self) -> Option<Entity<V>> {
        self.modal
            .as_ref()
            .and_then(|modal| modal.view.clone().downcast::<V>().ok())
    }

    /// A plugin's window over the app is open: its dialog (API 0.5) or its large window (0.12).
    pub(super) fn plugin_window_open(&self) -> bool {
        self.modal_is::<PluginDialog>()
    }

    /// What a plugin's window or page of Settings asks opens over it, not in its place.
    fn plugin_ground_open(&self) -> bool {
        crate::frame::settings_view::is_open(self) || self.plugin_window_open()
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
            super::plugin_requests::ask_pending(this, window, cx)
        });
        cx.notify();
    }

    /// A plugin's form or text question can be shown now: no overlay window is open, or Settings
    /// or a plugin's window are and nothing is over them yet — the plugin's own page asked (Other
    /// Ways to sign in, an organization's ID), its large window did (a note for a chat). Otherwise
    /// it waits ([`super::plugin_requests::ask_pending`]).
    pub(crate) fn can_ask_plugin_question(&self) -> bool {
        self.modal.is_none() || (self.plugin_ground_open() && self.over.is_none())
    }

    /// Opens a plugin's dialog: over Settings or the plugin's window when they are open
    /// ([`Self::over`]), as the overlay window otherwise.
    pub(crate) fn open_plugin_dialog<V: ManagedView>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) {
        if !self.plugin_ground_open() {
            return self.toggle_dialog(window, cx, build);
        }
        self.open_over(ModalKind::Dialog, window, cx, build);
    }

    /// Opens a plugin's list or menu: over Settings or the plugin's window when they are open and
    /// nothing is over them, as the overlay window otherwise.
    pub(crate) fn open_plugin_popup<V: ManagedView>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) {
        if self.plugin_ground_open() && self.over.is_none() {
            return self.open_over(ModalKind::Popup, window, cx, build);
        }
        self.toggle_modal(window, cx, build);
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
        let mut subscriptions =
            vec![
                cx.subscribe_in(&view, window, |this, _, _: &DismissEvent, window, cx| {
                    this.dismiss_over(window, cx)
                }),
            ];
        if kind == ModalKind::Popup {
            subscriptions.push(
                cx.on_focus_out(&focus_handle, window, |this, _, window, cx| {
                    this.dismiss_over(window, cx)
                }),
            );
        }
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
            super::plugin_requests::ask_pending(this, window, cx)
        });
        cx.notify();
    }

    /// [`Self::leave`] for the dialog over Settings.
    fn leave_over(&mut self, mut over: Modal, cx: &mut Context<Self>) {
        over._subscriptions.clear();
        self.closed(&over, cx);
        self.leaving_over = crate::base::motion::enabled().then(|| Leaving::new(over));
    }

    /// A closed overlay window fades out (`crate::base::motion`): drawn without input — its
    /// subscriptions go now, so it can't close the next one — until its exit ends.
    fn leave(&mut self, mut modal: Modal, cx: &mut Context<Self>) {
        modal._subscriptions.clear();
        self.closed(&modal, cx);
        self.leaving_modal = crate::base::motion::enabled().then(|| Leaving::new(modal));
    }

    /// An overlay window has just closed, however it went: the plugins hear that their windows
    /// in it are out of sight — a plugin's dialog, the blocks of a plugin's Settings page (API
    /// 0.5).
    fn closed(&mut self, modal: &Modal, cx: &mut Context<Self>) {
        if let Ok(dialog) = modal.view.clone().downcast::<PluginDialog>() {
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
        let height = f32::from(window.viewport_size().height);
        let popup_top = popup_top(height);
        let mut layers = self.render_modal_backdrops(ui);
        if let Some(leaving) = &self.leaving_modal {
            layers.push(Self::leaving_layer(
                leaving,
                "modal-leaving",
                popup_top,
                window,
            ));
        }
        if let Some(modal) = &self.modal {
            layers.extend(Self::open_layer(
                modal,
                "modal",
                popup_top,
                Rc::new(cx.listener(|this, _, window, cx| this.dismiss_modal(window, cx))),
            ));
        }
        layers.extend(self.render_over(ui, window, cx));
        layers
    }

    /// A closed overlay window: it shrinks toward where it came from.
    fn leaving_layer(
        leaving: &Leaving<Modal>,
        id: &'static str,
        popup_top: f32,
        window: &Window,
    ) -> AnyElement {
        let progress = leaving.progress(window);
        let modal = &leaving.value;
        let view = div()
            .id((id, modal.view.entity_id().as_u64()))
            .when(modal.kind == ModalKind::Viewer, |view| view.size_full())
            .child(modal.view.clone());
        // Inert inside the placement: an anchored popup is deferred, prepainted after (and outside)
        // whatever is around it.
        let view = match modal.anchor {
            Some(anchor) => crate::base::motion::leaving_from(view, progress, anchor),
            None => crate::base::motion::leaving_style(view, progress, Self::modal_origin(modal))
                .into_any_element(),
        };
        Self::place_modal(modal, popup_top, crate::base::motion::inert(view))
    }

    /// An open overlay window, and under a popup without an anchor the shield whose click closes
    /// it.
    fn open_layer(
        modal: &Modal,
        id: &'static str,
        popup_top: f32,
        dismiss: Rc<Dismiss>,
    ) -> Vec<AnyElement> {
        let popup = modal.kind == ModalKind::Popup;
        let shield = (popup && modal.anchor.is_none()).then(|| {
            let dismiss = dismiss.clone();
            Self::click_shield((id, 1usize), move |event, window, cx| {
                dismiss(event, window, cx)
            })
        });
        // The popup takes the mouse: a click on its row must not reach what lies under it (a
        // plugin's board tab, a tree) — that would take the focus and close the popup before the
        // click's mouse-up chose the row.
        let view = div()
            .occlude()
            .when(modal.kind == ModalKind::Viewer, |view| view.size_full())
            .when(popup && modal.anchor.is_some(), |view| {
                view.on_mouse_down_out(move |event, window, cx| dismiss(event, window, cx))
            })
            .child(modal.view.clone());
        // It grows out of where it was called: its anchor point (wherever the window's edges moved
        // it), or the top middle of the window.
        let view_id = (id, modal.view.entity_id().as_u64());
        let view = match modal.anchor {
            Some(anchor) => crate::base::motion::Appear::pop(Self::modal_origin(modal))
                .apply_from(view_id, anchor, view),
            None => crate::base::motion::Appear::dialog().apply(view_id, view),
        };
        shield
            .into_iter()
            .chain([Self::place_modal(modal, popup_top, view)])
            .collect()
    }

    /// The shade under a dialog, over the whole window as under a question. It takes the clicks below
    /// the title bar; the title bar itself stays in reach: the window is moved by it.
    fn dialog_shade(ui: UiColors) -> Div {
        div().absolute().inset_0().bg(ui.backdrop).child(
            div()
                .occlude()
                .absolute()
                .top(px(TITLE_BAR_HEIGHT))
                .bottom_0()
                .left_0()
                .right_0(),
        )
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
            let backdrop = Self::dialog_shade(ui)
                .id("dialog-backdrop")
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

    /// The dialog over Settings or a plugin's window ([`Self::over`]) and its backdrop, which dims
    /// them and takes their clicks while it is open; a popup over them dims nothing.
    pub(super) fn render_over(
        &mut self,
        ui: UiColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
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
        let kind = self
            .over
            .as_ref()
            .or(self.leaving_over.as_ref().map(|leaving| &leaving.value))
            .map(|over| over.kind);
        // A viewer's veil is deeper than a dialog's backdrop.
        let backdrop = match kind {
            Some(ModalKind::Viewer) => Some(
                crate::media::image_popup::veil(ui)
                    .absolute()
                    .top(px(TITLE_BAR_HEIGHT))
                    .bottom_0()
                    .left_0()
                    .right_0(),
            ),
            Some(ModalKind::Dialog) => Some(Self::dialog_shade(ui)),
            Some(ModalKind::Popup) | None => None,
        };
        if let Some(backdrop) = backdrop {
            let backdrop = backdrop.id("over-backdrop").with_transition_from(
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
        }
        if let Some(leaving) = &self.leaving_over {
            layers.push(Self::leaving_layer(
                leaving,
                "over-leaving",
                POPUP_TOP_MIN,
                window,
            ));
        }
        if let Some(over) = &self.over {
            layers.extend(Self::open_layer(
                over,
                "over",
                POPUP_TOP_MIN,
                Rc::new(cx.listener(|this, _, window, cx| this.dismiss_over(window, cx))),
            ));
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

    /// An overlay window's place: a dialog in the middle of the window (over the backdrop), a viewer over
    /// everything under the title bar, a popup at its anchor or `popup_top` from the top of the window.
    pub(super) fn place_modal(modal: &Modal, popup_top: f32, view: impl IntoElement) -> AnyElement {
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
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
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
                .top(px(popup_top))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(view)
                .into_any_element(),
        }
    }

    /// Everything under the title bar while a popup or project search is over it: a click there only
    /// closes the window, whatever it lands on — the text's selection and scrolling stay. Nothing is
    /// dimmed: the window's own shadow sets it apart. The title bar stays in reach — its buttons
    /// put one search window in place of another.
    fn click_shield(
        id: impl Into<ElementId>,
        on_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        div()
            .id(id)
            .occlude()
            .absolute()
            .top(px(TITLE_BAR_HEIGHT))
            .bottom_0()
            .left_0()
            .right_0()
            .on_any_mouse_down(move |event, window, cx| {
                // The focus goes back where it was, not to what is under the shield.
                window.prevent_default();
                on_click(event, window, cx);
            })
            .into_any_element()
    }

    /// Project search is a window over the islands (it sizes and places itself under the title bar);
    /// a click outside closes it. Closed, it fades out a moment, taking no input.
    pub(super) fn render_project_search(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let search = self.project_search.read(cx);
        let Some(view) = search.present(div().child(self.project_search.clone())) else {
            return Vec::new();
        };
        let shield = search.is_open().then(|| {
            Self::click_shield(
                "project-search-shield",
                cx.listener(|this, _, window, cx| this.hide_project_search(window, cx)),
            )
        });
        let view = div()
            .absolute()
            .top(px(TITLE_BAR_HEIGHT))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(view)
            .into_any_element();
        shield.into_iter().chain([view]).collect()
    }

    /// Hides project search (a click outside, another window in its place): the keyboard goes back
    /// where it was, if it was still in the search.
    fn hide_project_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let inside = self
            .project_search
            .focus_handle(cx)
            .contains_focused(window, cx);
        self.project_search.update(cx, |search, cx| search.hide(cx));
        if inside || window.focused(cx).is_none() {
            self.leave_project_search(window, cx);
        }
    }

    /// The keyboard goes back where project search was opened from — a chat's draft, the tree, the
    /// editor; to the active tab when a result has been opened.
    fn leave_project_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let previous = self
            .project_search
            .update(cx, |search, _| search.take_previous_focus());
        match previous {
            Some(previous) => window.focus(&previous),
            None => self.focus_active(window, cx),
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
            // The file finder offers the files looked at lately.
            cx.observe_self(|this, cx| {
                if let (Some(root), Some(path)) = (this.root(), this.active_path(cx)) {
                    recent_files::record(root, &path, cx);
                }
            }),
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
                    ProjectSearchEvent::FocusEditor => this.leave_project_search(window, cx),
                },
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_opens_under_the_title_bar_and_not_too_low() {
        assert!((popup_top(820.) - 106.6).abs() < 0.01);
        assert_eq!(popup_top(1400.), POPUP_TOP_MAX);
        assert_eq!(popup_top(320.), POPUP_TOP_MIN);
    }
}

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, DismissEvent, Div, EventEmitter, FocusHandle, Focusable, Render,
    Window, px,
};

use crate::api::MergeViewEvent;
use crate::model::merge::Side;
use crate::ui::merge::{
    AcceptLeftChange, AcceptRightChange, ApplyResult, Dismiss, JumpToSource, MergeView,
    NextConflict, PreviousConflict, ResolveSimpleConflicts, State,
};
use flux_base::components as ui;
use flux_base::theme::Theme;

const WIDTH: f32 = 1360.;
const HEIGHT: f32 = 840.;

/// What is left of the workspace around the window.
const AROUND: (f32, f32) = (56., 92.);

/// The window's border, on both sides.
const BORDERS: f32 = 2.;

impl EventEmitter<MergeViewEvent> for MergeView {}

impl EventEmitter<DismissEvent> for MergeView {}

impl MergeView {
    /// The file's name.
    pub fn title(&self) -> String {
        self.path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The conflicted file: opening it again finds this window.
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    fn actions(root: Div, cx: &mut Context<Self>) -> Div {
        // ⌘S in the result would ask where to save a document without a path: Apply writes it.
        root.capture_action(cx.listener(|_, _: &crate::Save, _, cx| cx.stop_propagation()))
            .on_action(cx.listener(|this, _: &NextConflict, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousConflict, _, cx| this.step(false, cx)))
            .on_action(
                cx.listener(|this, _: &AcceptLeftChange, _, cx| this.take_current(Side::Left, cx)),
            )
            .on_action(
                cx.listener(|this, _: &AcceptRightChange, _, cx| {
                    this.take_current(Side::Right, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &ApplyResult, window, cx| this.apply(window, cx)))
            .on_action(
                cx.listener(|this, _: &JumpToSource, window, cx| this.jump_to_source(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ResolveSimpleConflicts, _, cx| this.resolve_simple(cx)),
            )
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.close(window, cx)))
            .on_action(cx.listener(|this, _: &crate::Cancel, window, cx| this.close(window, cx)))
    }

    /// ⎋, the ✕, a click beside the window.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(MergeViewEvent::Close, window, cx)
    }
}

impl Focusable for MergeView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.state {
            State::Ready(panes) => panes.result.focus_handle(cx),
            _ => self.focus_handle.clone(),
        }
    }
}

impl Render for MergeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let size = window.viewport_size();
        let width = WIDTH.min(f32::from(size.width) - AROUND.0).floor();
        let height = HEIGHT.min(f32::from(size.height) - AROUND.1).floor();
        let inner = width - BORDERS;
        self.prepare(window, cx);
        let body: AnyElement = match &self.state {
            State::Ready(panes) => self.render_texts(panes, inner, cx),
            _ => self.render_note(cx),
        };
        let root = ui::window(ui).key_context("MergeView");
        Self::actions(root, cx)
            .track_focus(&self.focus_handle)
            .w(px(width))
            .h(px(height))
            .child(self.render_header(cx))
            .child(self.render_toolbar(window, cx))
            .children(self.render_captions(inner, cx))
            .child(body)
            .child(self.render_footer(window, cx))
    }
}

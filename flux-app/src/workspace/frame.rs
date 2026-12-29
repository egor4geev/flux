//! The frame of the window around what it shows: the title bar, the tool strips at the sides, the
//! islands between them and the status bar.

use gpui::{Context, Div, IntoElement, Window, div, prelude::*, px};

use super::{IslandLook, Workspace};
use crate::base::{components as ui, settings};
use crate::frame::launchpad::{self, RestorePanelLayout, StripViews, ToggleSidebar};

/// The actions of the strips and the status bar, registered on the window's root.
pub(super) fn frame_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|this, _: &launchpad::ToggleBoards, w, cx| this.toggle_library(w, cx)),
    )
    .on_action(|_: &RestorePanelLayout, _, cx| launchpad::restore_layout(cx))
    .on_action(cx.listener(|this, _: &ToggleSidebar, window, cx| this.toggle_sidebar(window, cx)))
    // With no project's window in front, the welcome guide shows them (`welcome::init`).
    .on_action(
        cx.listener(|this, _: &crate::welcome::ShowShortcuts, window, cx| {
            crate::welcome::open_keys(this, window, cx)
        }),
    )
}

impl Workspace {
    /// The title bar, the launchpad and the islands (the tree on the left; on the right, the tabs,
    /// the find bar, and the text, a terminal tab, or the empty editor; under them, the terminal
    /// panel), the status bar.
    pub(super) fn render_frame(
        &mut self,
        look: IslandLook,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let IslandLook {
            ui,
            flat,
            gap,
            line,
            ..
        } = look;
        let main = self.render_main_island(look, window, cx);
        // The islands of tool windows glide open and closed (`IslandGlide`, `island_slot`); their
        // sizes across the window are their tools' and their borders.
        let tree = self.render_left_island(look, window, cx);
        let bottom = self.render_bottom_island(look, window, cx);
        let main = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(gap))
            .child(main)
            .children(bottom);
        let right = self.render_right_island(look, window, cx);
        let (workspace_islands, flows_island) = self.render_layers(tree, main, right, look, window);
        // The tool strips stand on the frame at the sides of the islands. Flat: no glow, and lines
        // under the title bar and over the status bar.
        let StripViews {
            left,
            right: right_strip,
            vacant,
        } = launchpad::render(self, cx);
        let edge = |taken: bool| if taken || flat { 0. } else { gap };
        let status = settings::panels(cx).status_bar;
        #[cfg(feature = "scenario")]
        let standalone =
            crate::app::scenario::active_standalone(cx).map(IntoElement::into_any_element);
        #[cfg(not(feature = "scenario"))]
        let standalone: Option<gpui::AnyElement> = None;
        let standalone = standalone.or_else(|| self.library.standalone());
        let gallery = self.library.gallery();
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .when(!flat, |frame| frame.child(ui::frame_glow(ui)))
            .child(self.render_title_bar(window, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .pl(px(edge(left.is_some())))
                    .pr(px(edge(right_strip.is_some())))
                    .pb(px(edge(status)))
                    .flex()
                    .flex_row()
                    .gap(px(gap))
                    .when(flat, |row| row.border_y_1().border_color(line))
                    .children(left)
                    .child(div().relative().flex_1().min_w_0().min_h_0().when_else(
                        gallery.is_some(),
                        |area| area.children(gallery),
                        |area| area.children(workspace_islands).children(flows_island),
                    ))
                    .children(right_strip)
                    .children(vacant)
                    .when_some(standalone, |area, solo| {
                        area.child(div().absolute().inset_0().child(solo))
                    }),
            )
            .when(status, |frame| {
                frame.child(self.render_status_row(window, cx))
            })
    }
}

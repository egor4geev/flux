//! The frame of the window around what it shows: the title bar, the tool strips at the sides, the
//! islands between them and the status bar.

use gpui::{Context, Div, IntoElement, Window, div, prelude::*, px};

use super::{IslandLook, Workspace};
use crate::base::components as ui;
use crate::frame::launchpad;

/// The actions of the strips and the status bar, registered on the window's root.
pub(super) fn frame_actions(root: Div, _: &mut Context<Workspace>) -> Div {
    root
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
        // On the left, the launchpad (the tool strip) on the frame, followed by the islands. Flat:
        // no glow, and lines under the title bar and over the status bar.
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .when(!flat, |frame| frame.child(ui::frame_glow(ui)))
            .child(self.render_title_bar(window, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .pl(px(if flat { 0. } else { 2. }))
                    .pr(px(gap))
                    .flex()
                    .flex_row()
                    .gap(px(gap))
                    .when(flat, |row| row.border_y_1().border_color(line))
                    .child(launchpad::render(self, cx))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .children(workspace_islands)
                            .children(flows_island),
                    ),
            )
            .child(self.render_status_row(window, cx))
    }
}

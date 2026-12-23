use flux_fs::EntryKind;
use gpui::prelude::*;
use gpui::{Action, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::theme::Theme;
use crate::i18n::tr;
use crate::project::model::file_tree::ROW_INSET;
use crate::project::ui::file_tree::{
    CollapseAll, FileTreePanel, NewFile, NewFolder, ToggleOpen, drop_overlay,
};

/// The hover group of the header: "new file" and "new folder" show under the pointer.
const HEADER_GROUP: &str = "file-tree-header";

impl FileTreePanel {
    /// The header: the panel's name, "collapse all" and "hide" on the right; "new file" and "new
    /// folder" join them under the pointer. A drop on it moves into the root, a left click on its
    /// empty area clears the selection, and a right click opens the root's menu.
    pub(in crate::project::ui::file_tree) fn render_header(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let dropping_root = self.drop_strength(|target| target == self.root, window);
        div()
            .id("file-tree-header")
            .relative()
            .flex_none()
            .h(px(ui::metrics(cx).tab_strip))
            .group(HEADER_GROUP)
            .pl(px(14.))
            .pr(px(ROW_INSET))
            .flex()
            .items_center()
            .gap_0p5()
            .when(dropping_root > 0., |header| {
                header.child(
                    drop_overlay(ui)
                        .top(px(ROW_INSET))
                        .bottom(px(2.))
                        .opacity(dropping_root),
                )
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.secondary_click(None, event.position, window, cx)
                }),
            )
            .child(
                div()
                    .id("file-tree-header-empty")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(div().truncate().child(tr("Project")))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            window.focus(&this.focus_handle);
                            this.clear_selection(cx);
                        }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_0p5()
                    .opacity(0.)
                    .group_hover(HEADER_GROUP, |buttons| buttons.opacity(1.))
                    .child(self.header_button(
                        ("new-file", IconName::FilePlus, tr("New File")),
                        &NewFile,
                        window,
                        cx,
                        |this, window, cx| this.new_entry(EntryKind::File, window, cx),
                    ))
                    .child(self.header_button(
                        ("new-folder", IconName::FolderPlus, tr("New Folder")),
                        &NewFolder,
                        window,
                        cx,
                        |this, window, cx| this.new_entry(EntryKind::Dir, window, cx),
                    )),
            )
            .child(self.header_button(
                ("collapse-all", IconName::CollapseAll, tr("Collapse All")),
                &CollapseAll,
                window,
                cx,
                |this, window, cx| this.collapse_all(&CollapseAll, window, cx),
            ))
            .child(self.header_button(
                ("hide-tree", IconName::Minus, tr("Hide")),
                &ToggleOpen,
                window,
                cx,
                |_, window, cx| window.dispatch_action(Box::new(ToggleOpen), cx),
            ))
    }

    /// Title bar button: the tooltip shows the key binding from the tree's keymap; a click moves
    /// focus to the tree and runs the action.
    fn header_button(
        &self,
        (id, name, label): (&'static str, IconName, &'static str),
        action: &dyn Action,
        window: &Window,
        cx: &mut Context<Self>,
        run: fn(&mut Self, &mut Window, &mut Context<Self>),
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let keys = ui::shortcut_in(action, &self.focus_handle, window, cx);
        ui::icon_button(id, name, ui)
            .tooltip(ui::tooltip(label, keys))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                window.focus(&this.focus_handle);
                run(this, window, cx)
            }))
    }
}

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, MouseButton, MouseDownEvent, Render, Window, div, px,
    uniform_list,
};

use crate::model::commit::details::{Row, row_depth};
use crate::ui::changed_files::ChangedFiles;
use crate::ui::commit::details::{
    Collapse, CollapseAll, Expand, ExpandAll, JumpToSource, SelectNext, SelectPrevious, ShowDiff,
    ToggleTree,
};
use crate::ui::rows::{self, FileLine, GroupLine, RowLook};
use flux_base::components as ui;
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, folder_icon};
use flux_base::motion;
use flux_base::theme::{Theme, UiColors};

impl ChangedFiles {
    /// The buttons over the list: the grouping, and the folders all at once while they are shown.
    pub(crate) fn tools(
        files: &gpui::Entity<Self>,
        ui: UiColors,
        cx: &gpui::App,
    ) -> Vec<AnyElement> {
        let grouped = flux_base::settings::group_changed_files(cx);
        let mut tools = vec![
            ui::toggle_button("files-group", IconName::Folder, grouped, ui)
                .tooltip(ui::tooltip(tr("Group by Directory"), None))
                .on_click(|_, _, cx| Self::toggle_grouping(cx))
                .into_any_element(),
        ];
        if grouped {
            let button = |id, icon, label, expanded: bool| {
                let files = files.clone();
                ui::icon_button(id, icon, ui)
                    .tooltip(ui::tooltip(label, None))
                    .on_click(move |_, _, cx| {
                        files.update(cx, |files, cx| files.set_all(expanded, cx))
                    })
                    .into_any_element()
            };
            let expand = tr("Expand All");
            let collapse = tr("Collapse All");
            tools.insert(0, button("files-expand", IconName::ExpandAll, expand, true));
            tools.insert(
                1,
                button("files-collapse", IconName::CollapseAll, collapse, false),
            );
        }
        tools
    }

    fn render_row(
        &self,
        at: usize,
        focused: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let row = &self.rows[at];
        let look = RowLook {
            selected: self.selected == Some(at),
            focused,
        };
        let base = rows::row(("changed-file", at), look, ui, cx)
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click(at, event, window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.secondary_click(at, event.position, window, cx)
                }),
            );
        let element = match row {
            Row::Dir {
                path,
                label,
                expanded,
                ..
            } => rows::group(
                base,
                GroupLine {
                    name: label.clone().into(),
                    count: None,
                    detail: None,
                    strong: false,
                    icon: Some(
                        folder_icon(*expanded, &ui)
                            .render()
                            .size(px(14.))
                            .into_any_element(),
                    ),
                    openness: self.disclosure.chevron(path, *expanded, window),
                    check: None,
                    indent: row_depth(row),
                },
                ui,
            ),
            Row::File { index, depth } => {
                let change = &self.files[*index].change;
                let (dir, name) = change.path.rsplit_once('/').unwrap_or(("", &change.path));
                let dir = match &change.orig_path {
                    Some(old) => Some(trf("← {0}", &[old]).into()),
                    None if self.grouped => None,
                    None => Some(dir.to_string().into()),
                };
                let line = FileLine {
                    name: name.to_string().into(),
                    dir,
                    status: change.status,
                    indent: *depth,
                    check: None,
                    stats: self.counts.get(&change.path).copied(),
                };
                rows::file(base, line, ui)
            }
        };
        motion::unfold_style(element, self.disclosure.unfold(at, window)).into_any_element()
    }
}

impl Render for ChangedFiles {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_grouping(cx);
        let focused = self.contains_focus(window, cx);
        let list = uniform_list(
            "changed-files",
            self.rows.len(),
            cx.processor(move |this, range: Range<usize>, window, cx| {
                range
                    .map(|at| this.render_row(at, focused, window, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.scroll.clone())
        .size_full();
        div()
            .key_context("CommitDetails")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_selection(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_selection(-1, cx)))
            .on_action(cx.listener(|this, _: &Expand, _, cx| this.set_expanded(true, cx)))
            .on_action(cx.listener(|this, _: &Collapse, _, cx| this.set_expanded(false, cx)))
            .on_action(cx.listener(|this, _: &ShowDiff, _, cx| this.open(cx)))
            .on_action(
                cx.listener(|this, _: &JumpToSource, window, cx| this.jump_to_source(window, cx)),
            )
            .on_action(cx.listener(|_, _: &ToggleTree, _, cx| Self::toggle_grouping(cx)))
            .on_action(cx.listener(|this, _: &ExpandAll, _, cx| this.set_all(true, cx)))
            .on_action(cx.listener(|this, _: &CollapseAll, _, cx| this.set_all(false, cx)))
            .size_full()
            .px(px(6.))
            .child(list)
            .child(ContextMenu::slot(
                "changed-files-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}

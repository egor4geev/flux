//! The popup: the search field with Fetch in it, the state of the repository, the rows, the keys.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, Render, Window, div, px, uniform_list};

use crate as git;
use crate::ui::branches::popup::implementations::measures::{
    FOOTER_HEIGHT, HEADER_HEIGHT, LIST_INSET, list_height, popup_width,
};
use crate::ui::branches::popup::{
    BranchesPopup, Collapse, Confirm, Dismiss, Expand, SelectNext, SelectNextPage, SelectPrevious,
    SelectPreviousPage, ToggleFavorite,
};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, Theme, UiColors};

impl BranchesPopup {
    fn render_header(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let git = self.git.read(cx);
        let busy = git.activity().is_some();
        let remotes = (0..git.repos().len()).any(|repo| !git.refs(repo).remotes.is_empty());
        let fetch_keys = ui::shortcut_for(&git::Fetch, cx);
        let typed = !self.query.read(cx).is_empty();
        let fetch = ui::icon_button("branches-fetch", IconName::Refresh, ui);
        let fetch = match (remotes, busy) {
            (false, _) => {
                fetch.tooltip(ui::tooltip(tr("No remote repository to fetch from"), None))
            }
            (true, true) => fetch,
            (true, false) => fetch
                .tooltip(ui::tooltip(tr("Fetch"), fetch_keys))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(git::Fetch), cx)),
        };
        div()
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .pl(px(14.))
            .pr_2()
            .flex()
            .items_center()
            .gap(px(10.))
            .border_b_1()
            .border_color(ui.divider)
            .child(icon(IconName::Search, ui.text_muted).size(px(15.)))
            .child(div().flex_1().min_w_0().child(self.query.clone()))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .when(typed, |buttons| {
                        buttons.child(
                            ui::icon_button("branches-clear", IconName::Close, ui)
                                .tooltip(ui::tooltip(tr("Clear"), None))
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.query.update(cx, |query, cx| query.set_text("", cx));
                                })),
                        )
                    })
                    .child(ui::available(fetch, remotes && !busy)),
            )
    }

    fn render_list(&self, extra: f32, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let count = self.rows.len();
        let row = ui::metrics(cx).row;
        let height = list_height(count, row, self.anchor.y, extra, window.viewport_size());
        let placement = self.placement.clone();
        div()
            .on_children_prepainted(move |children, _, _| {
                placement.list.set(children.first().copied())
            })
            // The rows move under the pointer: the submenu of one of them would be left behind.
            .on_scroll_wheel(cx.listener(|this, _, _, cx| {
                this.hover_task = None;
                if this.submenu.take().is_some() {
                    cx.notify();
                }
            }))
            .child(
                uniform_list(
                    "branch-rows",
                    count,
                    cx.processor(|this, range: Range<usize>, window, cx| {
                        range
                            .map(|index| this.render_row(index, window, cx))
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(self.scroll.clone())
                .h(height),
            )
            .into_any_element()
    }

    /// In place of the rows: repositories are being looked for, or there are none.
    fn render_empty(&self, ui: UiColors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let git = self.git.read(cx);
        if git.is_discovering() {
            let searching = div()
                .h(px(92.))
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .text_color(ui.text_muted)
                .child(ui::pulse_dot("branches-discovering", 7., ui.accent))
                .child(tr("Looking for repositories…"));
            return Some(searching.into_any_element());
        }
        if !git.repos().is_empty() {
            return None;
        }
        if git.can_create_repo() {
            let detail = tr("Git keeps the history of the project in it.");
            let create = ui::primary_button("create-repo", tr("Create Repository"), true, ui)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.create_repo(cx)));
            let empty = ui::empty_state(IconName::Branch, tr("No Git repository"), detail, ui)
                .child(create.mt_1());
            return Some(empty.into_any_element());
        }
        let detail = trf(
            "Open a folder with a repository: {0}",
            &[&flux_base::keymap::shortcut("workspace::Open", "cmd-o")],
        );
        let empty = ui::empty_state(IconName::Branch, tr("No Git repository"), detail, ui);
        Some(empty.into_any_element())
    }

    /// The keys of the footer, for what is selected.
    fn hints(&self, empty: bool) -> Vec<(&'static str, &'static str)> {
        if empty {
            return vec![("esc", tr("close"))];
        }
        if self.submenu.is_some() {
            return vec![
                ("↑↓", tr("navigate")),
                ("↵", tr("run")),
                ("esc", tr("back")),
            ];
        }
        match self.rows.get(self.selected) {
            Some(row) if row.branch().is_some() => vec![
                ("→", tr("actions")),
                ("␣", tr("favorite")),
                ("esc", tr("close")),
            ],
            _ => vec![
                ("↑↓", tr("navigate")),
                ("↵", tr("open")),
                ("esc", tr("close")),
            ],
        }
    }

    fn render_footer(&self, empty: bool, ui: UiColors) -> Div {
        div()
            .flex_none()
            .h(px(FOOTER_HEIGHT))
            .px(px(13.))
            .flex()
            .items_center()
            .border_t_1()
            .border_color(ui.divider)
            .child(ui::hint_bar(&self.hints(empty), ui))
    }
}

/// The keys of the popup.
fn popup_actions(root: Div, cx: &mut Context<BranchesPopup>) -> Div {
    root.on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(true, false, cx)))
        .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(false, false, cx)))
        .on_action(cx.listener(|this, _: &SelectNextPage, _, cx| this.step(true, true, cx)))
        .on_action(cx.listener(|this, _: &SelectPreviousPage, _, cx| this.step(false, true, cx)))
        .on_action(cx.listener(|this, _: &Expand, _, cx| this.expand(cx)))
        .on_action(cx.listener(|this, _: &Collapse, _, cx| this.collapse(cx)))
        .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
        .on_action(cx.listener(|this, _: &ToggleFavorite, _, cx| this.toggle_favorite(cx)))
        .on_action(cx.listener(|this, _: &Dismiss, _, cx| this.dismiss(cx)))
}

impl Render for BranchesPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        self.clamp_selection();
        let empty = self.render_empty(ui, cx);
        let nothing = empty.is_some();
        let (state, extra) = match self.render_state(cx) {
            Some((line, height)) => (Some(line), height),
            None => (None, 0.),
        };
        let list = match empty {
            Some(empty) => empty,
            None => self.render_list(extra, window, cx),
        };
        let popover = ui::popover(ui)
            .flex_none()
            .w(popup_width(window.viewport_size()))
            .min_h(self.least_height(window, cx))
            .flex()
            .flex_col()
            .child(self.render_header(ui, cx))
            .children(state)
            .child(div().flex_1().py(px(LIST_INSET)).child(list))
            .child(self.render_footer(nothing, ui))
            .children(self.render_submenu_over(window, cx));
        let placement = self.placement.clone();
        popup_actions(div(), cx)
            .key_context("BranchesPopup")
            .relative()
            .flex()
            .items_start()
            .on_children_prepainted(move |children, _, _| {
                placement.popup.set(children.first().copied())
            })
            .font_family(theme::ui_font())
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground)
            .child(popover)
            .children(self.render_submenu_beside(window, cx))
    }
}

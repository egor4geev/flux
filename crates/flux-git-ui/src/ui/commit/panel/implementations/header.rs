//! The panel's head: its tabs, the big window and closing on the right, the toolbar of the tab under them.

use gpui::prelude::*;
use gpui::{Action, ClickEvent, Context, FontWeight, SharedString, Window, div, px};

use crate::api::CommitPanelEvent;
use crate::ui::commit::panel::{
    CollapseAll, CommitPanel, CommitTab, ExpandAll, OpenChangesWindow, Refresh, Rollback, ShowDiff,
    ToggleGroupByDirectory,
};
use crate::{self as git};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_base::theme::Theme;

const HEAD: f32 = 40.;

const TAB: f32 = 27.;

/// The toolbar of the active tab, under the tabs.
const TOOLBAR: f32 = 32.;

impl CommitPanel {
    /// "Commit" and "Stash N": pills, as the tabs of the prototype; on the right — the big window with the diff and
    /// closing (in the big window itself neither is there: it has its own cross).
    pub(in crate::ui::commit::panel) fn render_tabs(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let tab = |id: &'static str,
                   label: &'static str,
                   count: usize,
                   tab: CommitTab,
                   cx: &mut Context<Self>| {
            let active = self.tab == tab;
            div()
                .id(id)
                .flex_none()
                .h(px(TAB))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(5.))
                .rounded(px(7.))
                .cursor_pointer()
                .text_size(px(13.))
                .when(active, |tab| {
                    tab.bg(ui.pressed)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui.foreground)
                })
                .when(!active, |tab| {
                    tab.text_color(ui.text_soft)
                        .hover(move |style| style.bg(ui.hover))
                })
                .child(label)
                .children((count > 0).then(|| {
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(ui.text_muted)
                        .child(count.to_string())
                }))
                // A click on a tab is a move into it: its list takes focus.
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.set_tab(tab, cx);
                    this.focus_changes(window, cx);
                }))
        };
        let bar = div()
            .flex_none()
            .h(px(HEAD))
            .pl_2()
            .pr(px(6.))
            .flex()
            .items_center()
            .gap(px(3.))
            .child(tab("commit-tab", tr("Commit"), 0, CommitTab::Commit, cx))
            .child(tab(
                "commit-tab-stash",
                tr("Stash"),
                self.stashes,
                CommitTab::Stash,
                cx,
            ))
            .child(div().flex_1());
        if self.in_window {
            return bar;
        }
        let hide = ui::shortcut_for(&git::ToggleCommitWindow, cx);
        let big = ui::shortcut_for(&OpenChangesWindow, cx);
        bar.child(
            ui::icon_button("commit-big", IconName::Fit, ui)
                .tooltip(ui::tooltip(tr("Open in a big window with the diff"), big))
                .on_click(
                    cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(CommitPanelEvent::OpenWindow)),
                ),
        )
        .child(
            ui::icon_button("commit-hide", IconName::Minus, ui)
                .tooltip(ui::tooltip(tr("Hide"), hide))
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(CommitPanelEvent::Hide))),
        )
    }

    /// The toolbar of the tab shown, under the tabs.
    pub(in crate::ui::commit::panel) fn render_toolbar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let bar = div()
            .flex_none()
            .h(px(TOOLBAR))
            .px_2()
            .flex()
            .items_center()
            .gap(px(1.));
        if self.tab == CommitTab::Stash {
            return bar.child(self.stash.read(cx).toolbar(&self.stash, window, cx));
        }
        let ui = Theme::ui(cx);
        let button = |id: &'static str,
                      name: IconName,
                      label: &'static str,
                      action: Box<dyn Action>,
                      on: Option<bool>| {
            let keys = ui::shortcut_in(action.as_ref(), &self.focus_handle, window, cx);
            let button = match on {
                Some(on) => ui::toggle_button(id, name, on, ui),
                None => ui::icon_button(id, name, ui),
            };
            let focus = self.focus_handle.clone();
            button
                .w(px(27.))
                .h(px(26.))
                .rounded(px(RADIUS_SM))
                .tooltip(ui::tooltip(SharedString::from(label), keys))
                .on_click(move |_, window, cx| {
                    window.focus(&focus);
                    window.dispatch_action(action.boxed_clone(), cx)
                })
        };
        bar.child(button(
            "commit-refresh",
            IconName::Refresh,
            tr("Refresh"),
            Box::new(Refresh),
            None,
        ))
        .child(button(
            "commit-rollback",
            IconName::Rollback,
            tr("Rollback…"),
            Box::new(Rollback),
            None,
        ))
        .child(button(
            "commit-diff",
            IconName::Diff,
            tr("Show Diff"),
            Box::new(ShowDiff),
            None,
        ))
        .child(button(
            "commit-group",
            IconName::Folder,
            tr("Group by Directory"),
            Box::new(ToggleGroupByDirectory),
            Some(self.group_by_directory),
        ))
        .child(div().flex_1())
        .child(button(
            "commit-stash",
            IconName::Stash,
            tr("Stash Changes…"),
            Box::new(git::StashChanges),
            None,
        ))
        .child(button(
            "commit-expand",
            IconName::ExpandAll,
            tr("Expand All"),
            Box::new(ExpandAll),
            None,
        ))
        .child(button(
            "commit-collapse",
            IconName::CollapseAll,
            tr("Collapse All"),
            Box::new(CollapseAll),
            None,
        ))
    }
}

//! How the window looks: the sides and the tabs over a list and what it shows.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    Action, AnyElement, Bounds, ClickEvent, Context, DismissEvent, Div, FontWeight, MouseButton,
    MouseDownEvent, Pixels, Render, Window, canvas, div, point, px, relative, uniform_list,
};

use crate::actions::{OpenCompareDiff, OpenSource, PickCompared, ShowCommitInLog, ShowHistory};
use crate::log_actions::OpenCommitFile;
use crate::model::branches::dialogs::{is_hash, revision_label};
use crate::push_dialog::now_seconds;
use crate::ui::changed_files::ChangedFiles;
use crate::ui::compare::{
    CommitRow, CompareDialog, Dismiss, FocusCommits, FocusFiles, Loading, OpenDiff, SelectNext,
    SelectPrevious, SwitchTab, Tab,
};
use crate::ui::rows::{self, CommitText, RowLook};
use flux_base::components as ui;
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{Theme, UiColors};
use flux_editor::diff_view::{NextDifference, PreviousDifference};

const WIDTH: f32 = 1320.;
const HEIGHT: f32 = 800.;

/// What is left of the workspace around the window.
const AROUND: (f32, f32) = (56., 92.);

const HEAD: f32 = 44.;
const BAR: f32 = 46.;
const ROW: f32 = 44.;

/// The lists' shares of the window.
const COMMITS_SHARE: f32 = 0.54;
const FILES_SHARE: f32 = 0.32;

impl CompareDialog {
    /// What `action` opens is a tab under this window: it closes, and the workspace gets the action.
    fn leave_for(&mut self, action: &dyn Action, window: &mut Window, cx: &mut Context<Self>) {
        let action = action.boxed_clone();
        cx.emit(DismissEvent);
        window.defer(cx, move |window, cx| window.dispatch_action(action, cx));
    }

    fn render_head(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        div()
            .flex_none()
            .h(px(HEAD))
            .pl(px(16.))
            .pr(px(10.))
            .flex()
            .items_center()
            .gap(px(9.))
            .border_b_1()
            .border_color(ui.divider)
            .child(icon(IconName::Swap, ui.text_soft).size(px(15.)))
            .child(
                div()
                    .flex_1()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Comparison")),
            )
            .child(
                ui::icon_button("compare-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close"), Some("⎋".into())))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(DismissEvent))),
            )
    }

    fn render_bar(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let swaps = self.right.is_some();
        div()
            .flex_none()
            .h(px(BAR))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(ui.divider)
            .text_size(px(13.))
            .child(self.render_side(true, ui, cx))
            .when(swaps, |bar| {
                bar.child(
                    ui::icon_button("compare-swap", IconName::Swap, ui)
                        .tooltip(ui::tooltip(tr("Swap the Sides"), None))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.swap(cx))),
                )
            })
            .when(!swaps, |bar| {
                bar.child(icon(IconName::ArrowRight, ui.dim).size(px(13.)))
            })
            .child(self.render_side(false, ui, cx))
            .child(div().flex_1())
            .when(swaps, |bar| bar.child(self.render_tabs(ui, cx)))
    }

    /// A side: the branch it is, with the menu of the others under it.
    fn render_side(&self, left: bool, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
        let (name, glyph) = match (left, &self.right) {
            (true, _) => (self.left.clone(), IconName::Branch),
            (false, Some(right)) => (right.clone(), IconName::Branch),
            (false, None) => (tr("Working copy").to_string(), IconName::File),
        };
        let glyph = if is_hash(&name) {
            IconName::Commit
        } else {
            glyph
        };
        let name = revision_label(&name);
        let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let measured = bounds.clone();
        div()
            .id(if left {
                "compare-left"
            } else {
                "compare-right"
            })
            .relative()
            .flex_shrink()
            .min_w(px(60.))
            .h(px(28.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(7.))
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.divider)
            .bg(ui.editor)
            .cursor_pointer()
            .hover(move |style| style.border_color(ui.dim))
            .child(
                canvas(move |at, _, _| measured.set(at), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(icon(glyph, ui.text_soft).size(px(13.)).flex_none())
            .child(div().min_w_0().truncate().child(name))
            .child(
                icon(IconName::ChevronDown, ui.dim)
                    .size(px(11.))
                    .flex_none(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    let at = bounds.get();
                    let under = point(at.left(), at.bottom() + px(4.));
                    this.open_side_menu(left, under, window, cx)
                }),
            )
    }

    fn render_tabs(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let part = |label: &'static str, count: Option<usize>| {
            div()
                .flex()
                .gap(px(6.))
                .child(label)
                .children(
                    count.map(|count| div().text_color(ui.text_muted).child(count.to_string())),
                )
                .into_any_element()
        };
        let commits = match &self.commits {
            Loading::Ready((left, right)) => Some(left.len() + right.len()),
            _ => None,
        };
        let files = match &self.files_read {
            Loading::Ready(()) => Some(self.files.read(cx).len()),
            _ => None,
        };
        let this = cx.entity();
        self.segments.control(
            "compare-tabs",
            self.tab as usize,
            24.,
            [part(tr("Commits"), commits), part(tr("Files"), files)],
            move |index, window, cx| {
                let tab = if index == 0 { Tab::Commits } else { Tab::Files };
                this.update(cx, |this, cx| this.show_tab(tab, window, cx))
            },
            ui,
        )
    }

    fn render_body(&self, window: &Window, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let error = match (self.tab, &self.commits, &self.files_read) {
            (Tab::Commits, Loading::Failed(error), _) | (Tab::Files, _, Loading::Failed(error)) => {
                Some(error.clone())
            }
            _ => None,
        };
        if let Some(error) = error {
            let retry = ui::text_button("compare-retry", tr("Retry"), false, ui)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.load(cx)));
            return ui::empty_state(IconName::Warning, tr("Couldn’t compare"), error, ui)
                .size_full()
                .child(retry)
                .into_any_element();
        }
        if self.same(cx) {
            let detail = match &self.right {
                Some(right) => trf(
                    "{0} and {1} have the same commits and files.",
                    &[&self.left, right],
                ),
                None => trf("The working copy is the same as {0}.", &[&self.left]),
            };
            return ui::empty_state(IconName::CheckCircle, tr("No differences"), detail, ui)
                .size_full()
                .into_any_element();
        }
        let (share, list, shown) = match self.tab {
            Tab::Commits => (
                COMMITS_SHARE,
                self.render_commits(window, cx),
                self.details.clone().into_any_element(),
            ),
            Tab::Files => (
                FILES_SHARE,
                self.render_files(ui, cx),
                self.diff.clone().into_any_element(),
            ),
        };
        let diff = self.tab == Tab::Files;
        div()
            .size_full()
            .flex()
            .child(
                div()
                    .flex_none()
                    .w(relative(share))
                    .h_full()
                    .border_r_1()
                    .border_color(ui.divider)
                    .child(list),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    // The editors' square backgrounds keep away from the round corner.
                    .when(diff, |pane| {
                        pane.pb(px(ui::RADIUS_XL))
                            .rounded_br(px(ui::RADIUS_XL))
                            .bg(ui.editor)
                    })
                    .child(shown),
            )
            .into_any_element()
    }

    /// Both sides are the same, as far as they are read.
    fn same(&self, cx: &Context<Self>) -> bool {
        let no_commits = match &self.commits {
            Loading::Ready((left, right)) => left.is_empty() && right.is_empty(),
            _ => self.right.is_none(),
        };
        let no_files =
            matches!(self.files_read, Loading::Ready(())) && self.files.read(cx).len() == 0;
        no_commits && no_files
    }

    fn render_files(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        if let Loading::Reading = self.files_read {
            return reading(ui);
        }
        let count = self.files.read(cx).len();
        if count == 0 {
            return ui::empty_state(IconName::Diff, tr("The files are the same"), "", ui)
                .size_full()
                .into_any_element();
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .h(px(34.))
                    .pl(px(14.))
                    .pr(px(8.))
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.text_soft)
                            .child(trf("Changed files · {0}", &[&count.to_string()])),
                    )
                    .children(ChangedFiles::tools(&self.files, ui, cx)),
            )
            .child(div().flex_1().min_h_0().child(self.files.clone()))
            .into_any_element()
    }

    fn render_commits(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        if let Loading::Reading = self.commits {
            return reading(ui);
        }
        let focused = self.focus_handle.is_focused(window);
        let now = now_seconds();
        div()
            .size_full()
            .px(px(6.))
            .child(
                uniform_list(
                    "compare-commits",
                    self.rows.len(),
                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|row| this.render_row(row, focused, now, cx))
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(self.scroll.clone())
                .size_full(),
            )
            .into_any_element()
    }

    fn render_row(
        &self,
        row: usize,
        focused: bool,
        now: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let line = || {
            div()
                .h(px(ROW))
                .px(px(8.))
                .flex()
                .text_size(px(12.5))
                .text_color(ui.text_muted)
        };
        let commit = match self.rows[row] {
            CommitRow::Header(left) => {
                let right_name = self.right.clone().unwrap_or_default();
                let label = match left {
                    true => trf("In {0}, not in {1}", &[&self.left, &right_name]),
                    false => trf("In {0}, not in {1}", &[&right_name, &self.left]),
                };
                let count = match &self.commits {
                    Loading::Ready((commits, _)) if left => commits.len(),
                    Loading::Ready((_, commits)) => commits.len(),
                    _ => 0,
                };
                return line()
                    .items_end()
                    .pb(px(8.))
                    .gap_2()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .child(count.to_string())
                    .into_any_element();
            }
            CommitRow::Nothing => {
                return line()
                    .items_start()
                    .child(tr("No such commits"))
                    .into_any_element();
            }
            CommitRow::Commit(..) => self.commit_at(row),
        };
        let Some(commit) = commit else {
            return line().into_any_element();
        };
        let look = RowLook {
            selected: self.selected == Some(row),
            focused,
        };
        let text = CommitText {
            short: &commit.short,
            summary: &commit.summary,
            author: &commit.author,
            time: commit.time,
        };
        let frame = rows::row(("compare-commit", row), look, ui, cx).h(px(ROW));
        rows::commit_lines(frame, text, None, now, ui)
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.focus_list(window, cx);
                this.select(Some(row), cx);
                if event.click_count() == 2 {
                    this.focus_shown(window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_commit_menu(row, event.position, window, cx)
                }),
            )
            .into_any_element()
    }

    /// The keys and the actions of the window.
    fn actions(root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|_, _: &flux_editor::Cancel, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_selection(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_selection(-1, cx)))
            .on_action(cx.listener(|this, _: &OpenDiff, window, cx| this.focus_shown(window, cx)))
            .on_action(cx.listener(|this, _: &FocusFiles, window, cx| this.focus_shown(window, cx)))
            .on_action(
                cx.listener(|this, _: &FocusCommits, window, cx| this.focus_list(window, cx)),
            )
            .on_action(cx.listener(|this, _: &SwitchTab, window, cx| {
                let tab = match this.tab {
                    Tab::Commits => Tab::Files,
                    Tab::Files => Tab::Commits,
                };
                this.show_tab(tab, window, cx)
            }))
            .on_action(cx.listener(|this, action: &PickCompared, _, cx| {
                this.pick(action.left, action.name.clone(), cx)
            }))
            .on_action(cx.listener(|this, action: &NextDifference, window, cx| {
                let diff = this.diff.clone();
                diff.update(cx, |diff, cx| diff.send(action, window, cx))
            }))
            .on_action(
                cx.listener(|this, action: &PreviousDifference, window, cx| {
                    let diff = this.diff.clone();
                    diff.update(cx, |diff, cx| diff.send(action, window, cx))
                }),
            )
            // The parent may be in the list; otherwise the log shows it.
            .on_action(cx.listener(|this, action: &ShowCommitInLog, window, cx| {
                if !this.select_oid(&action.oid, cx) {
                    this.leave_for(action, window, cx)
                }
            }))
            .on_action(cx.listener(|this, action: &OpenCompareDiff, window, cx| {
                this.leave_for(action, window, cx)
            }))
            .on_action(cx.listener(|this, action: &OpenCommitFile, window, cx| {
                this.leave_for(action, window, cx)
            }))
            .on_action(cx.listener(|this, action: &OpenSource, window, cx| {
                this.leave_for(action, window, cx)
            }))
            .on_action(cx.listener(|this, action: &ShowHistory, window, cx| {
                this.leave_for(action, window, cx)
            }))
    }
}

/// Rows to come.
fn reading(ui: UiColors) -> AnyElement {
    div()
        .p(px(16.))
        .flex()
        .flex_col()
        .gap(px(14.))
        .children([280., 210., 320., 240.].map(|width| ui::skeleton(width, ui)))
        .into_any_element()
}

impl Render for CompareDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let size = window.viewport_size();
        let width = WIDTH.min(f32::from(size.width) - AROUND.0);
        let height = HEIGHT.min(f32::from(size.height) - AROUND.1);
        let body = self.render_body(window, ui, cx);
        let root = ui::window(ui).key_context("CompareDialog");
        Self::actions(root, cx)
            .track_focus(&self.focus_handle)
            .w(px(width))
            .h(px(height))
            .child(self.render_head(ui, cx))
            .child(self.render_bar(ui, cx))
            .child(div().flex_1().min_h_0().child(body))
            .child(ContextMenu::slot(
                "compare-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}

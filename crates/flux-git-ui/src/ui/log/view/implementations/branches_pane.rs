use std::ops::Range;

use flux_git::RefKind;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, SharedString, Stateful, Window, div, px,
    uniform_list,
};

use crate::model::log::view::{BranchRow, branch_rows, section_rows};
use crate::ui::log::view::GitLogView;
use crate::{self as git};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::tr;
use flux_base::icons::{self, IconName, icon};
use flux_base::motion::unfold_style;
use flux_base::theme::{Theme, UiColors};

const ROW: f32 = 26.;

impl GitLogView {
    /// A click on a branch in the pane: the log shows that branch (again — all).
    pub(in crate::ui::log::view) fn filter_by_branch(
        &mut self,
        branch: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.set_filter(|filter| filter.revs = branch.into_iter().collect(), cx);
    }

    fn branch_rows(&self, cx: &App) -> Vec<BranchRow> {
        branch_rows(&self.git.read(cx).refs(self.repo), &self.collapsed)
    }

    /// Where the rows of each open section are, for the disclosure.
    pub(in crate::ui::log::view) fn track_sections(&mut self, rows: &[BranchRow]) {
        self.disclosure.rows_changed(|key| section_rows(rows, key));
    }

    pub(in crate::ui::log::view) fn render_branches(
        &mut self,
        width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let rows = self.branch_rows(cx);
        self.track_sections(&rows);
        let list = uniform_list(
            "git-log-branches",
            rows.len(),
            cx.processor(move |this, range: Range<usize>, window, cx| {
                range
                    .filter_map(|at| Some(this.render_branch(at, rows.get(at)?, ui, window, cx)))
                    .collect::<Vec<_>>()
            }),
        )
        .size_full();
        div()
            .flex_none()
            .w(px(width))
            .h_full()
            .p(px(6.))
            .border_r_1()
            .border_color(ui.divider)
            .child(list)
    }

    fn render_branch(
        &self,
        at: usize,
        row: &BranchRow,
        ui: UiColors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let filtered = self.filter.revs.first().map(String::as_str);
        let base = div()
            .id(("git-log-branch-row", at))
            .w_full()
            .h(px(ROW))
            .pr_2()
            .flex()
            .items_center()
            .gap(px(7.))
            .overflow_hidden()
            .whitespace_nowrap()
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .text_size(px(12.5));
        let row = match row {
            BranchRow::All => self
                .render_filter_row(base, None, filtered.is_none(), ui, cx)
                .pl(px(9.))
                .child(icon(IconName::GitLog, ui.accent).size(px(14.)).flex_none())
                .child(tr("All branches")),
            BranchRow::Head => self
                .render_filter_row(base, Some("HEAD"), filtered == Some("HEAD"), ui, cx)
                .pl(px(9.))
                .child(icon(IconName::Commit, ui.accent).size(px(14.)).flex_none())
                .child("HEAD"),
            BranchRow::Section {
                key,
                title,
                count,
                open,
            } => self.render_section(base, key, title, *count, *open, ui, window, cx),
            BranchRow::Ref {
                name,
                label,
                kind,
                current,
            } => {
                let glyph = match kind {
                    RefKind::Tag => IconName::Tag,
                    _ => IconName::Branch,
                };
                let checkout = git::CheckoutRef {
                    repo: self.repo,
                    name: name.clone(),
                    kind: *kind,
                };
                self.render_filter_row(base, Some(name), filtered == Some(name.as_str()), ui, cx)
                    .on_click(move |event: &ClickEvent, window, cx| {
                        if event.click_count() == 2 {
                            window.dispatch_action(Box::new(checkout.clone()), cx);
                        }
                    })
                    .pl(px(20.))
                    .tooltip(ui::tooltip(name.clone(), None))
                    .when(*current, |row| row.font_weight(FontWeight::SEMIBOLD))
                    .child(icon(glyph, ui.text_muted).size(px(14.)).flex_none())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(SharedString::from(label.clone())),
                    )
                    .children(
                        current.then(|| icon(IconName::Check, ui.accent).size(px(14.)).flex_none()),
                    )
            }
        };
        unfold_style(row, self.disclosure.unfold(at, window)).into_any_element()
    }

    /// A row whose click filters the log by `rev` (`None` — all the branches).
    fn render_filter_row(
        &self,
        row: Stateful<Div>,
        rev: Option<&str>,
        selected: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let rev = rev.map(str::to_string);
        row.text_color(if selected {
            ui.foreground
        } else {
            ui.text_soft
        })
        .map(|row| match selected {
            true => row.bg(ui.list_selected_inactive),
            false => row.hover(move |style| style.bg(ui.hover)),
        })
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                // The second press of a double click is a checkout.
                if event.click_count == 1 {
                    this.filter_by_branch(rev.clone().filter(|_| !selected), cx)
                }
            }),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn render_section(
        &self,
        row: Stateful<Div>,
        key: &str,
        title: &str,
        count: usize,
        open: bool,
        ui: UiColors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let turn = self.disclosure.chevron(&key.to_string(), open, window);
        let key = key.to_string();
        row.pl(px(7.))
            .gap(px(6.))
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(ui.text_soft)
            .hover(move |style| style.bg(ui.hover))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if !this.collapsed.remove(&key) {
                    this.collapsed.insert(key.clone());
                }
                let open = !this.collapsed.contains(&key);
                this.disclosure.toggled(key.clone(), open);
                cx.notify();
            }))
            .child(
                icons::chevron(turn, ui.text_muted)
                    .size(px(12.))
                    .flex_none(),
            )
            .child(title.to_string())
            .child(
                div()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(ui.text_muted)
                    .child(count.to_string()),
            )
    }
}

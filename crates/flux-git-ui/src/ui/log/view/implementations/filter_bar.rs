use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, ClickEvent, Context, Div, FontWeight, MouseButton, MouseDownEvent, Pixels,
    Stateful, anchored, canvas, deferred, div, point, px,
};
use std::cell::Cell;
use std::rc::Rc;

use crate::model::log::view::{LogColumns, format_day, local_offset};
use crate::ui::log::view::{ClearSearch, FilterKind, FilterMenu, GitLogView, LeaveSearch};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion::{self};
use flux_base::settings;
use flux_base::theme::{Theme, UiColors};
use flux_git::LogFilter;

const HEIGHT: f32 = 38.;

/// A value longer than this is cut.
const WIDEST: f32 = 170.;

/// The field of a filter whose value is typed.
const FIELD: f32 = 260.;

impl GitLogView {
    pub(in crate::ui::log::view) fn render_filter_bar(
        &self,
        columns: LogColumns,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let tree = settings::log_branches(cx);
        let label = match tree {
            true => tr("Hide the branches"),
            false => tr("Show the branches"),
        };
        let filtered = self.filter != LogFilter::default();
        div()
            .flex_none()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .h(px(HEIGHT))
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .border_b_1()
            .border_color(ui.divider)
            .text_size(px(12.5))
            .child(
                ui::toggle_button("git-log-branches-toggle", IconName::Sidebar, tree, ui)
                    .tooltip(ui::tooltip(label, None))
                    .on_click(|_, _, cx| Self::toggle_branches(cx)),
            )
            .child(
                div()
                    .key_context("GitLogSearch")
                    .on_action(
                        cx.listener(|this, _: &LeaveSearch, window, _| this.leave_search(window)),
                    )
                    .on_action(cx.listener(|this, _: &ClearSearch, window, cx| {
                        this.clear_search(window, cx)
                    }))
                    .flex_shrink()
                    .w(px(columns.search))
                    .min_w(px(80.))
                    .child(self.search.clone()),
            )
            .children(self.render_filters(columns.arrows, ui, cx))
            .when(filtered, |bar| {
                bar.child(
                    ui::icon_button("git-log-reset", IconName::Close, ui)
                        .tooltip(ui::tooltip(tr("Reset Filters"), None))
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.reset_filters(cx)),
                        ),
                )
            })
            .child(div().flex_1())
            .when(self.reading_shown() && !self.commits.is_empty(), |bar| {
                bar.child(
                    motion::Appear::fade().apply(
                        "git-log-reading",
                        div()
                            .whitespace_nowrap()
                            .text_color(ui.dim)
                            .child(tr("Reading…")),
                    ),
                )
            })
            .child(
                ui::icon_button("git-log-refresh", IconName::Refresh, ui)
                    .tooltip(ui::tooltip(tr("Refresh"), None))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.refresh(cx))),
            )
            .children(self.render_editing(ui, cx))
    }

    /// "Branch", "Author", "Date", "Paths": the ones in use say their values.
    fn render_filters(
        &self,
        arrows: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<Stateful<Div>> {
        let git = self.git.read(cx);
        let several_repos = git.repos().len() > 1;
        let repo_name = git.repo_name(self.repo);
        let filter = &self.filter;
        let joined = |values: &[String]| (!values.is_empty()).then(|| values.join(", "));
        let date = filter
            .since
            .map(|since| format_day(since + local_offset(since)));
        let filters = [
            (FilterMenu::Branch, tr("Branch"), joined(&filter.revs)),
            (FilterMenu::User, tr("User"), joined(&filter.authors)),
            (FilterMenu::Date, tr("Date"), date),
            (FilterMenu::Paths, tr("Paths"), joined(&filter.paths)),
        ];
        let repo = several_repos.then(|| (FilterMenu::Repo, tr("Repository"), Some(repo_name)));
        repo.into_iter()
            .chain(filters)
            .map(|(menu, name, value)| {
                let text = match (&value, menu) {
                    (None, _) => name.to_string(),
                    (Some(value), FilterMenu::Repo) => value.clone(),
                    (Some(value), FilterMenu::Date) => trf("Since {0}", &[value]),
                    (Some(value), _) => format!("{name}: {value}"),
                };
                let active = value.is_some() && menu != FilterMenu::Repo;
                self.render_filter(menu, text, active, arrows, ui, cx)
            })
            .collect()
    }

    fn render_filter(
        &self,
        menu: FilterMenu,
        text: String,
        active: bool,
        arrow: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let measured = bounds.clone();
        div()
            .id(("git-log-filter", menu as usize))
            .relative()
            .map(|filter| match active {
                // A long value gives its room to the buttons after it.
                true => filter.flex_shrink().min_w(px(48.)),
                false => filter.flex_none(),
            })
            .h(px(27.))
            .max_w(px(WIDEST))
            .px(px(if arrow { 7. } else { 6. }))
            .flex()
            .items_center()
            .gap_1()
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .whitespace_nowrap()
            .text_color(match active {
                true => ui.accent_text,
                false => ui.text_soft,
            })
            .map(|filter| match active {
                true => filter.bg(ui.accent_soft).font_weight(FontWeight::MEDIUM),
                false => filter.hover(move |style| style.bg(ui.hover).text_color(ui.foreground)),
            })
            .active(motion::press)
            .child(
                canvas(move |at, _, _| measured.set(at), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(div().min_w_0().truncate().child(text))
            .when(arrow, |filter| {
                let color = if active { ui.accent_text } else { ui.dim };
                filter.child(icon(IconName::ChevronDown, color).size(px(11.)).flex_none())
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    let at = bounds.get();
                    this.filter_at = point(at.left(), at.bottom() + px(4.));
                    match menu {
                        FilterMenu::Paths => this.edit_filter(FilterKind::Path, window, cx),
                        _ => this.open_filter_menu(menu, this.filter_at, window, cx),
                    }
                }),
            )
    }

    /// The field for a value that is typed, under its filter.
    fn render_editing(&self, ui: UiColors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let editing = self.editing.as_ref()?;
        let title = match editing.kind {
            FilterKind::User => tr("Author of the commits"),
            FilterKind::Since => tr("Commits since a date"),
            FilterKind::Path => tr("Paths in the repository"),
        };
        let wrong = editing.wrong.then(|| tr("Enter the date as YYYY-MM-DD"));
        let field = ui::popover(ui)
            .key_context("GitLogFilter")
            .occlude()
            .w(px(FIELD))
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(7.))
            .on_mouse_down_out(cx.listener(|this, _, window, cx| this.cancel_editing(window, cx)))
            .on_action(
                cx.listener(|this, _: &flux_base::input_dialog::Confirm, window, cx| {
                    this.apply_editing(window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &flux_base::input_dialog::Dismiss, window, cx| {
                    this.cancel_editing(window, cx)
                }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(ui.text_muted)
                    .child(title),
            )
            .child(editing.input.clone())
            .children(wrong.map(|text| div().text_size(px(12.)).text_color(ui.error).child(text)));
        let place = anchored()
            .position(editing.position)
            .snap_to_window_with_margin(px(8.))
            .child(motion::Appear::pop((0., 0.)).apply("git-log-field", field));
        Some(deferred(place).with_priority(1).into_any_element())
    }

    pub(in crate::ui::log::view) fn toggle_branches(cx: &mut gpui::App) {
        settings::set_log_branches(!settings::log_branches(cx), cx);
        cx.refresh_windows();
    }
}

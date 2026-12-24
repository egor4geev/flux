use flux_git::LogFilter;
use gpui::prelude::*;
use gpui::{ClickEvent, Context, MouseButton, MouseDownEvent, Window, div, px};

use crate::model::log::view::{LogScope, format_day, local_offset};
use crate::ui::log::view::{FilterKind, FilterMenu, GitLogView};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion::{self};
use flux_base::theme::{self, Theme};

const FILTER_BAR_HEIGHT: f32 = 36.;

impl GitLogView {
    pub(in crate::ui::log::view) fn render_filter_bar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let chip = |id: &'static str,
                    label: String,
                    active: bool,
                    menu: Option<FilterMenu>,
                    cx: &mut Context<Self>| {
            div()
                .id(id)
                .flex_none()
                .h(px(24.))
                .px_2()
                .flex()
                .items_center()
                .gap_1()
                .rounded(px(RADIUS_SM))
                .cursor_pointer()
                .text_color(if active {
                    ui.accent_text
                } else {
                    ui.text_muted
                })
                .when(active, |chip| chip.bg(ui.accent_soft))
                .hover(|style| style.bg(ui.hover).text_color(ui.foreground))
                .active(motion::press)
                .whitespace_nowrap()
                .child(label)
                .child(icon(IconName::ChevronDown, ui.dim).size(px(10.)))
                .when_some(menu, |chip, menu| {
                    chip.on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.open_filter_menu(menu, event.position, window, cx)
                        }),
                    )
                })
        };
        let git = self.git.read(cx);
        let several_repos = git.repos().len() > 1;
        let repo_name = git.repo_name(self.repo);
        let filter = &self.filter;
        let branch = match filter.revs.first() {
            Some(rev) => trf("Branch: {0}", &[rev]),
            None => tr("Branch").to_string(),
        };
        let user = match filter.authors.as_slice() {
            [] => tr("User").to_string(),
            [one] => trf("User: {0}", &[one]),
            many => trf("User: {0}", &[&many.join(", ")]),
        };
        let date = match filter.since {
            None => tr("Date").to_string(),
            Some(since) => trf("Since {0}", &[&format_day(since + local_offset(since))]),
        };
        let paths = match filter.paths.as_slice() {
            [] => tr("Paths").to_string(),
            paths => trf("Paths: {0}", &[&paths.join(", ")]),
        };
        let all = self.scope == LogScope::All;
        let filtered = *filter != LogFilter::default();
        let bar = div()
            .flex_none()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .h(px(FILTER_BAR_HEIGHT))
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .text_size(px(theme::TEXT_SM));
        let bar = if all {
            bar.child(
                ui::toggle_button(
                    "git-log-branches-toggle",
                    IconName::Branch,
                    self.branches_shown(),
                    ui,
                )
                .tooltip(ui::tooltip(tr("Branches"), None))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.branches_open = Some(!this.branches_shown());
                    cx.notify();
                })),
            )
            .child(div().w(px(200.)).flex_none().child(self.search.clone()))
            .when(several_repos, |bar| {
                bar.child(chip(
                    "git-log-repo",
                    repo_name,
                    false,
                    Some(FilterMenu::Repo),
                    cx,
                ))
            })
            .child(chip(
                "git-log-branch",
                branch,
                !filter.revs.is_empty(),
                Some(FilterMenu::Branch),
                cx,
            ))
            .child(chip(
                "git-log-user",
                user,
                !filter.authors.is_empty(),
                Some(FilterMenu::User),
                cx,
            ))
            .child(chip(
                "git-log-date",
                date,
                filter.since.is_some(),
                Some(FilterMenu::Date),
                cx,
            ))
            .child(
                chip("git-log-paths", paths, !filter.paths.is_empty(), None, cx).on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.edit_filter(FilterKind::Path, window, cx)
                    }),
                ),
            )
        } else {
            let scope = match &self.scope {
                LogScope::Lines { path, start, end } => format!("{path}:{start}–{end}"),
                LogScope::File { path } => path.clone(),
                LogScope::All => String::new(),
            };
            bar.child(icon(IconName::History, ui.dim).size(px(14.)))
                .child(div().ml_1().text_color(ui.text_muted).child(scope))
        };
        let editing = self.editing.as_ref().map(|editing| {
            div()
                .key_context("GitLogFilter")
                .flex_none()
                .w(px(280.))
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
                .child(editing.input.clone())
        });
        let _ = window;
        bar.children(editing)
            .child(div().flex_1())
            .when(self.reading_shown(), |bar| {
                bar.child(motion::Appear::fade().apply(
                    "git-log-reading",
                    div().text_color(ui.dim).child(tr("Reading…")),
                ))
            })
            .when(all && filtered, |bar| {
                bar.child(
                    ui::icon_button("git-log-reset", IconName::Close, ui)
                        .tooltip(ui::tooltip(tr("Reset Filters"), None))
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.reset_filters(cx)),
                        ),
                )
            })
            .child(
                ui::icon_button("git-log-refresh", IconName::Refresh, ui)
                    .tooltip(ui::tooltip(tr("Refresh"), None))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.refresh(cx))),
            )
    }
}

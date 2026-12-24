//! The list of problems and what is there instead of it.

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, FontWeight, MouseButton, MouseDownEvent, SharedString, Stateful,
    Window, div, px, relative, uniform_list,
};

use crate::actions::{RestartServer, ShowServerLog};
use crate::api::ProblemVisit;
use crate::code_actions::ShowContextActions;
use crate::diagnostics::{Problem, Severity};
use crate::lsp::status::ServerRow;
use crate::model::locations::display_path;
use crate::model::problems::{ProblemRow, ProblemScope};
use crate::ui::problems::{
    ListView, ProblemsPanel, ServerCard, busy_server, server_cards, starting_server,
};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, file_icon, icon};
use flux_base::theme::{self, Theme, UiColors};

const ROW_HEIGHT: f32 = 27.;

/// The quieter words of a row: the folder, the source, the place.
const SMALL_TEXT: f32 = 11.5;

const ROW_GROUP: &str = "problem-row";

impl ProblemsPanel {
    /// The servers' cards and the list under them; an empty one says why it is empty.
    pub(in crate::ui::problems) fn render_list(
        &self,
        servers: &[ServerRow],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> ListView {
        let ui = Theme::ui(cx);
        let cards: Vec<AnyElement> = server_cards(servers)
            .into_iter()
            .enumerate()
            .map(|(index, card)| server_card(index, card, ui))
            .collect();
        let empty = self.rows.is_empty();
        let starting = starting_server(servers).filter(|_| empty && cards.is_empty());
        let counted = !empty || (cards.is_empty() && starting.is_none());
        let body = match starting {
            Some(message) => waiting(message, ui),
            None if !empty => self.render_rows_list(window, cx),
            // The card has said it all.
            None if !cards.is_empty() => div().flex_1().into_any_element(),
            None => {
                let (title, detail) = self.nothing_here(servers);
                ui::empty_state(IconName::CheckCircle, title, detail, ui)
                    .flex_1()
                    .min_h_0()
                    .into_any_element()
            }
        };
        ListView {
            cards,
            body,
            counted,
        }
    }

    /// The words of an empty list.
    fn nothing_here(&self, servers: &[ServerRow]) -> (&'static str, String) {
        let detail = match (self.scope, &self.active) {
            (ProblemScope::File, None) => {
                return (
                    tr("No file is open"),
                    tr("Open a file to see its problems.").to_string(),
                );
            }
            (ProblemScope::File, Some(_)) => {
                tr("There are no errors or warnings in this file.").to_string()
            }
            (ProblemScope::Project, _) if servers.is_empty() => {
                tr("Open a file with code, and the language server will check the project.")
                    .to_string()
            }
            (ProblemScope::Project, _) => busy_server(servers)
                .map(|name| trf("{0} is still checking the project.", &[&name]))
                .unwrap_or_default(),
        };
        (tr("No problems"), detail)
    }

    fn render_rows_list(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let focused = self.contains_focus(window, cx);
        uniform_list(
            "problems-list",
            self.rows.len(),
            cx.processor(move |this, range: Range<usize>, _, cx| {
                range
                    .map(|index| this.render_row(index, focused, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.scroll.clone())
        .flex_1()
        .min_h_0()
        .px_2()
        // A list counts its top padding twice: 4 pt under the header.
        .pt(px(2.))
        .pb_2()
        .into_any_element()
    }

    fn render_row(&self, index: usize, focused: bool, cx: &mut Context<Self>) -> AnyElement {
        match &self.rows[index] {
            ProblemRow::File(path) => self.render_file(index, path.clone(), cx),
            ProblemRow::Problem(path, at) => {
                self.render_problem(index, path.clone(), *at, focused, cx)
            }
        }
    }

    /// A file's heading: its name and the folder it is in.
    fn render_file(&self, index: usize, path: Arc<Path>, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let folder = path
            .parent()
            .map(|folder| display_path(folder, self.root.as_deref()))
            .unwrap_or_default();
        row("problem-file", index)
            .px(px(6.))
            .gap(px(7.))
            .text_size(px(12.5))
            .child(file_icon(&name, &ui).render().size(px(15.)))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .child(small(folder, ui).flex_shrink().min_w_0().truncate())
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_file_menu(path.clone(), event.position, window, cx)
                }),
            )
            .into_any_element()
    }

    /// A problem: what is wrong, who says so, where; the bulb shows the context actions there.
    fn render_problem(
        &self,
        index: usize,
        path: Arc<Path>,
        at: usize,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(problem) = self.files.of(&path).get(at) else {
            return row("problem", index).into_any_element();
        };
        let chosen = self
            .selected
            .as_ref()
            .is_some_and(|(known, place)| *place == at && *known == path);
        let mut lines = problem.message.lines();
        let message: SharedString = lines.next().unwrap_or_default().to_string().into();
        let more = lines.next().is_some();
        let fix = {
            let path = path.clone();
            ui::icon_button(("problem-actions", index), IconName::Bulb, ui)
                .size(px(ROW_HEIGHT))
                .opacity(0.)
                .group_hover(ROW_GROUP, |button| button.opacity(1.))
                .tooltip(ui::tooltip(
                    tr("Show Context Actions"),
                    ui::shortcut_for(&ShowContextActions, cx),
                ))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.open(path.clone(), at, ProblemVisit::Fix, cx)
                }))
        };
        let menu = path.clone();
        row("problem", index)
            .group(ROW_GROUP)
            .pl_6()
            .gap_2()
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .text_size(px(13.))
            .map(|row| match (chosen, focused) {
                (true, true) => row.bg(ui.accent_soft),
                (true, false) => row.bg(ui.list_selected),
                (false, _) => row.hover(move |style| style.bg(ui.hover)),
            })
            .child(severity_icon(problem, ui))
            .child(div().min_w_0().truncate().child(message))
            .children(problem.origin.clone().map(|origin| {
                small(origin, ui)
                    .flex_none()
                    .max_w(relative(0.3))
                    .truncate()
            }))
            .child(div().flex_1())
            .child(small(format!("{}:{}", problem.line, problem.column), ui).flex_none())
            .child(fix)
            .when(more, |row| {
                row.tooltip(ui::tooltip(problem.message.clone(), None))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open(path.clone(), at, ProblemVisit::Place, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_problem_menu(menu.clone(), at, event.position, window, cx)
                }),
            )
            .into_any_element()
    }
}

fn row(name: &'static str, index: usize) -> Stateful<Div> {
    div()
        .id((name, index))
        .w_full()
        .h(px(ROW_HEIGHT))
        .flex()
        .items_center()
        .overflow_hidden()
        .whitespace_nowrap()
}

fn small(text: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .text_size(px(SMALL_TEXT))
        .text_color(ui.text_muted)
        .child(text.into())
}

fn severity_icon(problem: &Problem, ui: UiColors) -> impl IntoElement {
    let name = match problem.severity {
        Severity::Error => IconName::Error,
        Severity::Warning => IconName::Warning,
        Severity::Info | Severity::Hint => IconName::Info,
    };
    let color = problem.severity.color(&ui).unwrap_or(ui.dim);
    icon(name, color).flex_none().size(px(15.))
}

/// A server is on its way: the list isn't empty, it isn't there yet.
fn waiting(message: String, ui: UiColors) -> AnyElement {
    let bar = |share: f32| div().w(relative(share)).child(ui::skeleton(4000., ui));
    div()
        .flex_1()
        .min_h_0()
        .px(px(18.))
        .py(px(14.))
        .flex()
        .flex_col()
        .gap(px(13.))
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(ui::pulse_dot("problems-starting", 7., ui.accent))
                .child(message),
        )
        .child(bar(0.52))
        .child(bar(0.38))
        .into_any_element()
}

fn server_card(index: usize, card: ServerCard, ui: UiColors) -> AnyElement {
    let restart = RestartServer(card.key.clone());
    let log = ShowServerLog(card.key);
    let text = div()
        .flex()
        .flex_col()
        .gap(px(9.))
        .child(
            div()
                .flex()
                .flex_col()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(card.title))
                .when(!card.detail.is_empty(), |text| text.child(card.detail)),
        )
        .child(
            div()
                .flex()
                .gap_2()
                .child(
                    ui::primary_button(("problems-restart", index), card.start, true, ui).on_click(
                        move |_, window, cx| window.dispatch_action(Box::new(restart.clone()), cx),
                    ),
                )
                .when(card.has_log, |buttons| {
                    buttons.child(
                        ui::quiet_button(("problems-log", index), tr("Show Log"), ui).on_click(
                            move |_, window, cx| window.dispatch_action(Box::new(log.clone()), cx),
                        ),
                    )
                }),
        );
    div()
        .flex_none()
        .px(px(14.))
        .py(px(10.))
        .child(ui::notice_with(card.kind, text, ui))
        .into_any_element()
}

//! The panel's frame: its height, its header with the scope and the arrows.

use gpui::prelude::*;
use gpui::{AnyElement, Context, DragMoveEvent, FontWeight, Render, Window, div, px};

use crate::api::{ProblemVisit, ProblemsEvent};
use crate::diagnostics::{NextProblem, PreviousProblem};
use crate::model::problems::ProblemScope;
use crate::ui::problems::{
    CopyMessage, FocusEditor, Hide, JumpToSource, ProblemsPanel, SelectFirst, SelectLast,
    SelectNext, SelectPrevious, ShowActions,
};
use flux_base::components as ui;
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, Theme};

const HEADER_HEIGHT: f32 = 34.;

/// The scopes in the order of their segments.
const SCOPES: [ProblemScope; 2] = [ProblemScope::Project, ProblemScope::File];

impl ProblemsPanel {
    /// `counted` — the list is the servers' word, not a guess while they start.
    fn render_header(&self, counted: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let chosen = SCOPES
            .iter()
            .position(|scope| *scope == self.scope)
            .unwrap_or(0);
        let parts = SCOPES.map(|scope| {
            let label = match scope {
                ProblemScope::Project => tr("Project"),
                ProblemScope::File => tr("This File"),
            };
            let count = self.files.count(scope, self.active.as_deref());
            div()
                .px(px(10.))
                .flex()
                .items_center()
                .gap_1p5()
                .child(label)
                .when(counted, |part| {
                    part.child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.text_muted)
                            .child(count.to_string()),
                    )
                })
                .into_any_element()
        });
        let panel = cx.weak_entity();
        let scopes = self.segments.control(
            "problems-scope",
            chosen,
            22.,
            parts,
            move |index, _, cx| {
                panel
                    .update(cx, |panel, cx| panel.set_scope(SCOPES[index], cx))
                    .ok();
            },
            ui,
        );
        let step = |id: &'static str, name: IconName, forward: bool| {
            let (title, keys) = match forward {
                true => (tr("Next Problem"), ui::shortcut_for(&NextProblem, cx)),
                false => (
                    tr("Previous Problem"),
                    ui::shortcut_for(&PreviousProblem, cx),
                ),
            };
            ui::icon_button(id, name, ui).tooltip(ui::tooltip(title, keys))
        };
        let previous = step("problems-previous", IconName::ArrowUp, false);
        let next = step("problems-next", IconName::ArrowDown, true);
        div()
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .pl(px(14.))
            .pr(px(9.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(theme::TEXT_SM))
            .child(icon(IconName::Warning, ui.text_muted).size(px(15.)))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Problems")),
            )
            .child(scopes.ml_2())
            .child(div().flex_1())
            .child(previous.on_click(cx.listener(|this, _, _, cx| this.step(false, cx))))
            .child(next.on_click(cx.listener(|this, _, _, cx| this.step(true, cx))))
            .child(
                ui::icon_button("problems-hide", IconName::Close, ui)
                    .tooltip(ui::tooltip(
                        tr("Hide"),
                        ui::shortcut_for(&crate::diagnostics::ToggleProblems, cx),
                    ))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ProblemsEvent::Hide))),
            )
    }

    fn actions(root: gpui::Div, cx: &mut Context<Self>) -> gpui::Div {
        root.on_action(cx.listener(|this, _: &SelectNext, _, cx| this.select_next(cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.select_previous(cx)))
            .on_action(cx.listener(|this, _: &SelectFirst, _, cx| this.select_first(cx)))
            .on_action(cx.listener(|this, _: &SelectLast, _, cx| this.select_last(cx)))
            .on_action(cx.listener(|this, _: &JumpToSource, _, cx| {
                this.open_chosen(ProblemVisit::Place, cx)
            }))
            .on_action(
                cx.listener(|this, _: &ShowActions, _, cx| this.open_chosen(ProblemVisit::Fix, cx)),
            )
            .on_action(cx.listener(|this, _: &CopyMessage, _, cx| this.copy_message(cx)))
            .on_action(cx.listener(|this, _: &NextProblem, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousProblem, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|_, _: &FocusEditor, _, cx| cx.emit(ProblemsEvent::FocusEditor)))
            .on_action(cx.listener(|_, _: &Hide, _, cx| cx.emit(ProblemsEvent::Hide)))
    }

    fn resize_handle(&self, cx: &Context<Self>) -> AnyElement {
        ui::bottom_island_resize_handle(
            "problems-resize",
            self.resizing,
            ui::resize_handle_center(ui::style(cx)),
            Theme::ui(cx),
        )
        .into_any_element()
    }
}

impl Render for ProblemsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.resizing &= cx.has_active_drag();
        let max_height =
            f32::from(window.viewport_size().height) * ui::BottomIslandHeight::MAX_SHARE;
        let height = self.height.get_within(max_height);
        let height_cell = self.height.clone();
        let servers = self.lsp.read(cx).overview();
        let list = self.render_list(&servers, window, cx);
        let root = div()
            .key_context("Problems")
            .track_focus(&self.focus_handle)
            .relative()
            // The island's width: as a cached view (`Workspace::render_bottom_tool`) it is laid
            // out on its own.
            .w_full()
            .h(px(height))
            .flex()
            .flex_col()
            .font_family(theme::ui_font())
            .on_drag_move(cx.listener(
                move |this, event: &DragMoveEvent<ui::DraggedBottomIslandEdge>, _, cx| {
                    let height = f32::from(event.bounds.bottom() - event.event.position.y)
                        - ui::resize_handle_center(ui::style(cx));
                    height_cell.set_within(height, max_height);
                    this.resizing = true;
                    cx.notify();
                },
            ));
        Self::actions(root, cx)
            .child(self.render_header(list.counted, cx))
            .children(list.cards)
            .child(list.body)
            .child(self.resize_handle(cx))
            .child(ContextMenu::slot(
                "problems-menu",
                self.menu.as_ref().map(|open| (&open.menu, open.position)),
            ))
    }
}

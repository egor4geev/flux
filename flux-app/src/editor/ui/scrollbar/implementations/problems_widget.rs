//! The problems widget at the top of the scrollbar.

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Hsla, IntoElement, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::settings::MarkdownLayout;
use crate::base::theme::{self, Theme, UiColors};
use crate::editor::Editor;
use crate::editor::diagnostics::{NextProblem, PreviousProblem, Severity};
use crate::editor::model::scrollbar::Kind;
use crate::editor::ui::markdown_preview;
use crate::editor::ui::scrollbar::{LANE_WIDTH, Look, kind};
use crate::i18n::{tr, trf};

/// The problems widget: its distance from the top and from what is at its right (the lane), its
/// buttons and height (with its padding and border).
const WIDGET_TOP: f32 = 6.;

const WIDGET_GAP: f32 = 4.;

const WIDGET_BUTTON: f32 = 20.;

const WIDGET_HEIGHT: f32 = WIDGET_BUTTON + 2. * 2. + 2.;

const WIDGET_GROUP: &str = "problems-widget";

/// The green check pops in from this scale.
const CHECK_SCALE: f32 = 0.6;

/// The Markdown layout buttons at the top right of an editor in Editor Only
/// (`markdown_preview::render_toolbar`: 3 buttons of 26 px with gaps, padding and a border, 14 px
/// from the edge) take that corner: the widget goes beside them.
const MARKDOWN_TOOLBAR_WIDTH: f32 = 14. + 3. * ui::ICON_BUTTON_SIZE + 2. * 2. + 2. * 2. + 2.;

const MARKDOWN_TOOLBAR_HEIGHT: f32 = ui::ICON_BUTTON_SIZE + 2. * 2. + 2.;

/// Narrower text areas show no widget.
const WIDGET_MIN_TEXT_WIDTH: f32 = 320.;

// --- The problems widget ---

/// The problems widget at the editor's top right (IntelliJ's inspection widget): the numbers of
/// errors, warnings and infos — a click goes to the next problem — and ↑ ↓ (⇧F2 / F2); a green
/// check when the file's language servers have looked at it and found nothing. Nothing in a field,
/// in a document no server checks, or while its servers are busy or couldn't load the project
/// before they ever found it clean. The check pops in, new numbers fade in, what it showed before
/// fades out over them.
pub(in crate::editor::ui::scrollbar) fn problems_widget(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Vec<AnyElement> {
    if kind(editor) != Kind::Document {
        return Vec::new();
    }
    let (errors, warnings) = editor.diagnostics.counts();
    let infos = editor
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Info)
        .count();
    let problems = errors + warnings + infos > 0;
    // The green check says the file is clean: only once its servers have looked at it — running,
    // with the project loaded and nothing in progress (a server that couldn't load the project
    // reports nothing at all). Then it stays while they are busy again (every save sets
    // rust-analyzer to work), until they find something or the file has no server.
    let settled = !editor.lsp.is_empty()
        && editor
            .lsp_store
            .as_ref()
            .and_then(|store| store.upgrade())
            .is_some_and(|store| store.read(cx).settled(cx.entity_id()));
    let unserved = editor.lsp.is_empty();
    let state = &mut editor.scrollbar.widget;
    if problems || unserved {
        state.clean = false;
    } else if settled {
        state.clean = true;
    }
    let look = if problems {
        Some(Look::Counts {
            errors,
            warnings,
            infos,
        })
    } else {
        state.clean.then_some(Look::Clean)
    };
    let since = state.show(look);
    let leaving = state
        .leaving
        .as_ref()
        .map(|leaving| (leaving.value, leaving.progress(window)));
    // A narrow editor (a split, a small window) keeps its text: the status bar has the numbers too.
    let narrow = editor
        .layout
        .as_ref()
        .is_some_and(|layout| layout.text_bounds.size.width < px(WIDGET_MIN_TEXT_WIDTH));
    if narrow {
        return Vec::new();
    }
    let mut elements = Vec::new();
    if let Some(look) = look {
        let curve = match look {
            Look::Clean => crate::base::motion::BOUNCE,
            Look::Counts { .. } => crate::base::motion::FADE,
        };
        let value = crate::base::motion::animate(since, curve, window);
        elements.push(widget(editor, look, value, cx).into_any_element());
    }
    if let Some((look, progress)) = leaving {
        // Over the new look, shrinking toward the edge it stands at; its own ids.
        let widget =
            crate::base::motion::leaving_style(widget(editor, look, 1., cx), progress, (1., 0.5));
        elements.push(
            crate::base::motion::inert(
                div()
                    .id("problems-widget-leaving")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .child(widget),
            )
            .into_any_element(),
        );
    }
    elements
}

/// The widget showing `look`, `value` of its way in (0 → 1): the check grows from small with a
/// bounce, the numbers fade in.
pub(crate) fn widget(
    editor: &mut Editor,
    look: Look,
    value: f32,
    cx: &mut Context<Editor>,
) -> gpui::Stateful<gpui::Div> {
    let ui = Theme::ui(cx);
    // The Markdown layout buttons sit at the top right in Editor Only.
    let markdown = markdown_preview::layout(editor, cx) == Some(MarkdownLayout::Editor);
    let (top, right) = if markdown {
        // Beside them, level with their middle.
        (
            WIDGET_TOP + (MARKDOWN_TOOLBAR_HEIGHT - WIDGET_HEIGHT) / 2.,
            MARKDOWN_TOOLBAR_WIDTH + WIDGET_GAP,
        )
    } else {
        (WIDGET_TOP, LANE_WIDTH + WIDGET_GAP)
    };
    let focus = editor.focus_handle.clone();
    let go = move |forward: bool| {
        let focus = focus.clone();
        move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
            // The actions reach the editor through the focus.
            window.focus(&focus);
            let action: Box<dyn gpui::Action> = if forward {
                Box::new(NextProblem)
            } else {
                Box::new(PreviousProblem)
            };
            window.dispatch_action(action, cx);
        }
    };
    let count = |name: IconName, color: Hsla, count: usize| {
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(icon(name, color).size(px(13.)))
            .child(count.to_string())
    };
    let (summary, problems, fade): (AnyElement, bool, f32) = match look {
        Look::Clean => {
            let check = crate::base::motion::Appear::pop((0.5, 0.5))
                .curve(crate::base::motion::BOUNCE)
                .scale(CHECK_SCALE)
                .style(
                    div()
                        .flex()
                        .child(icon(IconName::CheckCircle, ui.success).size(px(14.))),
                    value,
                );
            let summary = div()
                .id("problems-widget-none")
                .flex()
                .items_center()
                .justify_center()
                .size(px(WIDGET_BUTTON))
                .rounded(px(ui::RADIUS_SM))
                .child(check)
                .tooltip(ui::tooltip(tr("No problems"), None));
            (summary.into_any_element(), false, 1.)
        }
        Look::Counts {
            errors,
            warnings,
            infos,
        } => {
            let tooltip = if infos > 0 {
                trf(
                    "Errors: {0} · Warnings: {1} · Info: {2}",
                    &[&errors, &warnings, &infos],
                )
            } else {
                trf("Errors: {0} · Warnings: {1}", &[&errors, &warnings])
            };
            let summary = div()
                .id("problems-widget-counts")
                .flex()
                .items_center()
                .gap_2()
                .h(px(WIDGET_BUTTON))
                .px_1p5()
                .rounded(px(ui::RADIUS_SM))
                .cursor_pointer()
                .hover(move |style| style.bg(ui.hover))
                .when(errors > 0, |item| {
                    item.child(count(IconName::Error, ui.error, errors))
                })
                .when(warnings > 0, |item| {
                    item.child(count(IconName::Warning, ui.warning, warnings))
                })
                .when(infos > 0, |item| {
                    item.child(count(IconName::Info, ui.info, infos))
                })
                .tooltip(ui::tooltip(tooltip, ui::shortcut_for(&NextProblem, cx)))
                .on_click(go(true));
            (summary.into_any_element(), true, value.clamp(0., 1.))
        }
    };
    let arrow = |id: &'static str, name: IconName, label: &'static str, forward: bool| {
        let action: Box<dyn gpui::Action> = if forward {
            Box::new(NextProblem)
        } else {
            Box::new(PreviousProblem)
        };
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .size(px(WIDGET_BUTTON))
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .child(icon(name, ui.text_muted).size(px(13.)))
            .tooltip(ui::tooltip(
                tr(label),
                ui::shortcut_for(action.as_ref(), cx),
            ))
            .on_click(go(forward))
    };
    div()
        .id("problems-widget")
        .absolute()
        .top(px(top))
        .right(px(right))
        .flex()
        .items_center()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(ui::RADIUS_MD))
        // The text under it is hidden: the island's color without its glass; the border as
        // the Markdown layout buttons have.
        .bg(UiColors::tint(ui.island, 1.))
        .border_1()
        .border_color(ui.divider)
        .font_family(theme::UI_FONT)
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .block_mouse_except_scroll()
        .group(WIDGET_GROUP)
        .child(
            // Quieter until the mouse comes to it, as the Markdown layout buttons; an id, so it
            // brightens and dims smoothly.
            div()
                .id("problems-widget-content")
                .opacity(0.8)
                .group_hover(WIDGET_GROUP, |content| content.opacity(1.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .opacity(fade)
                        .child(summary)
                        .when(problems, |content| {
                            content
                                .child(arrow(
                                    "problems-widget-previous",
                                    IconName::ArrowUp,
                                    "Previous Problem",
                                    false,
                                ))
                                .child(arrow(
                                    "problems-widget-next",
                                    IconName::ArrowDown,
                                    "Next Problem",
                                    true,
                                ))
                        }),
                ),
        )
}

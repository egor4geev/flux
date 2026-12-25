//! The problems of a popup: what is wrong, who says so, and what can be done about it.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, SharedString, Stateful, div, px};

use crate::diagnostics::{Diagnostic, Problem, Severity};
use crate::ui::hover::Content;
use crate::{Editor, code_actions};
use flux_base::actions::Ask;
use flux_base::components::RADIUS_SM;
use flux_base::i18n::tr;
use flux_base::icons::{self, IconName, icon};
use flux_base::theme::{self, Theme, UiColors};

/// Each problem as a part of the popup: its text, its server's best fix; under the last one what
/// is there for all of them — "Fix with Claude" and "More actions · ⌥↵", the context actions at the
/// first problem (the caret goes there).
pub(in crate::ui::hover) fn problem_sections(
    editor: &Editor,
    content: &Content,
    cx: &mut Context<Editor>,
) -> Vec<AnyElement> {
    let ui = Theme::ui(cx);
    let id = content.key.0;
    let last = content.diagnostics.len().saturating_sub(1);
    let mut sections = Vec::with_capacity(content.diagnostics.len());
    for (index, problem) in content.diagnostics.iter().enumerate() {
        let mut links = Vec::new();
        if let Some(fix) = content.fixes.get(index).and_then(Option::as_ref) {
            let action = crate::actions::RunServerFix(fix.clone());
            let title = SharedString::from(fix.title().to_string());
            links.push(
                link(("hover-fix", id * 8 + index), ui)
                    .child(div().min_w_0().truncate().child(title))
                    .on_click(cx.listener(move |editor, _, window, cx| {
                        editor.hover.popup = None;
                        cx.notify();
                        window.dispatch_action(Box::new(action.clone()), cx);
                    })),
            );
        }
        if index == last {
            links.extend(shared_links(editor, content, cx));
        }
        sections.push(problem_section(problem, links, ui).into_any_element());
    }
    sections
}

fn link(id: (&'static str, usize), ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .min_w_0()
        .flex()
        .items_center()
        .gap_1()
        .px_1()
        .py_0p5()
        .rounded(px(RADIUS_SM))
        .cursor_pointer()
        .text_color(ui.accent_text)
        .hover(move |style| style.bg(ui.hover))
}

/// "Fix with Claude" for a file and the way to the context actions; nothing under mere hints.
fn shared_links(
    editor: &Editor,
    content: &Content,
    cx: &mut Context<Editor>,
) -> Vec<Stateful<Div>> {
    let problems: Vec<&Diagnostic> = content
        .diagnostics
        .iter()
        .filter(|d| d.severity != Severity::Hint)
        .collect();
    let Some(first) = problems.first() else {
        return Vec::new();
    };
    let ui = Theme::ui(cx);
    let id = content.key.0;
    let mut links = Vec::new();
    if let Some(path) = editor.document.path() {
        let link = link(("hover-fix-with-claude", id), ui);
        links.push(
            match flux_base::agent_registry::default_enabled_factory(cx) {
                Some(factory) => {
                    let agent = factory.descriptor();
                    let glyph = icons::agent_icon_name(&agent.icon);
                    let action = crate::actions::FixProblemsWithClaude {
                        path: path.to_path_buf(),
                        problems: problems.iter().map(|d| Problem::of(d, editor)).collect(),
                    };
                    link.child(icons::glyph(
                        glyph,
                        icons::agent_brand_color(agent, ui),
                        13.,
                    ))
                    .child(flux_base::actions::label_for(Ask::Fix, &agent.name))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(action.clone()), cx)
                    })
                }
                None => link
                    .child(icon(IconName::Agents, ui.text_muted).size(px(13.)))
                    .child(tr("Connect an agent…"))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(flux_base::actions::OpenSettings), cx)
                    }),
            },
        );
    }
    let start = first.range.start;
    let keys = flux_base::components::shortcut_for(&code_actions::ShowContextActions, cx);
    let label = match keys {
        Some(keys) => format!("{} · {keys}", tr("More actions")),
        None => tr("More actions").to_string(),
    };
    links.push(
        link(("hover-more-actions", id), ui)
            .child(label)
            .on_click(cx.listener(move |editor, _, window, cx| {
                editor.hover.popup = None;
                editor.select_range(start..start, cx);
                window.dispatch_action(Box::new(code_actions::ShowContextActions), cx);
            })),
    );
    links
}

/// The problem's mark and message, its code and source under it, then the links.
fn problem_section(problem: &Diagnostic, links: Vec<Stateful<Div>>, ui: UiColors) -> Div {
    let name = match problem.severity {
        Severity::Error => IconName::Error,
        Severity::Warning => IconName::Warning,
        Severity::Info | Severity::Hint => IconName::Info,
    };
    let color = problem.severity.color(&ui).unwrap_or(ui.dim);
    let source: Vec<&str> = [&problem.source, &problem.code]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect();
    div()
        .flex()
        .items_start()
        .gap_2()
        .child(icon(name, color).size(px(16.)).mt(px(1.)).flex_none())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(problem.message.clone())
                .when(!source.is_empty(), |column| {
                    column.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(ui.text_muted)
                            .child(source.join(" ")),
                    )
                })
                .when(!links.is_empty(), |column| {
                    column.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_x(px(8.))
                            .mt(px(2.))
                            .ml(px(-4.))
                            .text_size(px(theme::TEXT_SM))
                            .children(links),
                    )
                }),
        )
}

//! The list of values as it is drawn: the scopes with their variables, the watches with the field
//! for one more.

use std::ops::Range;

use flux_dap::{ScopeKind, Variable, VariableRow};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, Hsla, MouseButton, MouseDownEvent,
    SharedString, Stateful, Window, div, px, uniform_list,
};

use super::value_list::{depth, watch_of};
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::debug::Pace;
use crate::debug::actions::RemoveWatch;
use crate::debug::model::core_words::core_words;
use crate::debug::model::values::{ValueTone, in_line, tone};
use crate::debug::ui::panel::{DebugPanel, Pane, ValueRow};
use crate::i18n::{tr, trf};

const ROW: f32 = 24.;

/// A part of a value is so much to the right of it.
const INDENT: f32 = 14.;

const GROUP: &str = "debug-value";

/// A tooltip isn't a page.
const LONGEST_TOOLTIP: usize = 1500;

impl DebugPanel {
    pub(in crate::debug::ui::panel) fn render_values(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(session) = self.debugger.read(cx).session() else {
            return div().into_any_element();
        };
        let runs = session.pace() == Pace::Gone || session.is_over() || !session.has_stood();
        // The calls beside say it already.
        let said = self.fit().columns && self.shows(Pane::Stack);
        let nothing = (runs && !said).then(|| self.render_hint(cx));
        let lacks = session.lacks_variables().then(|| {
            let line = div()
                .flex_none()
                .h(px(ROW))
                .px(px(7.))
                .flex()
                .items_center();
            line.text_size(px(theme::TEXT_SM))
                .text_color(Theme::ui(cx).text_muted)
                .child(tr("No variables"))
        });
        let (variables, watches) = self.value_counts(cx);
        let list = uniform_list(
            "debug-values",
            ValueRow::count(variables, watches),
            cx.processor(move |this, range: Range<usize>, window: &mut Window, cx| {
                let focused = this.values.focus.contains_focused(window, cx);
                let at = this.value_row(cx);
                range
                    .map(|index| {
                        let row = ValueRow::at(index, variables, watches);
                        let here = (at == Some(index)).then_some(focused);
                        div()
                            .w_full()
                            .h(px(ROW))
                            .child(this.render_value_row(index, row, here, cx))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.values.scroll.clone())
        .flex_1()
        .min_h_0();
        div()
            .key_context("DebugRows")
            .track_focus(&self.values.focus)
            .size_full()
            .p(px(6.))
            .flex()
            .flex_col()
            .children(nothing)
            .children(lacks)
            .child(list)
            .into_any_element()
    }

    /// `here` — the keyboard is at the row, and whether it is in the list.
    fn render_value_row(
        &self,
        index: usize,
        row: ValueRow,
        here: Option<bool>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        if row == ValueRow::Watches {
            return title(tr("Watches"), ui).into_any_element();
        }
        if row == ValueRow::AddWatch {
            return div()
                .key_context("DebugField")
                .px(px(1.))
                .child(self.values.add.clone())
                .into_any_element();
        }
        let session = self.debugger.read(cx).session();
        let Some(value) = session.and_then(|session| row.row(session)) else {
            return div().into_any_element();
        };
        if let Some(edited) = &self.values.edited
            && watch_of(value) == Some(edited.index)
        {
            return div()
                .key_context("DebugField")
                .px(px(1.))
                .child(edited.input.clone())
                .into_any_element();
        }
        let (path, asked) = (value.path.clone(), value.path.clone());
        let watch = watch_of(value);
        let look = render_value(index, value, here, ui, cx);
        look.when_some(watch, |row, watch| {
            row.child(
                div()
                    .flex_1()
                    .flex()
                    .justify_end()
                    .opacity(0.)
                    .group_hover(GROUP, |cross| cross.opacity(1.))
                    .child(
                        ui::icon_button(("debug-unwatch", index), IconName::Close, ui)
                            .size(px(18.))
                            .tooltip(ui::tooltip(
                                tr("Remove"),
                                ui::shortcut_for(&RemoveWatch, cx),
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.remove_watch(watch, cx)
                            })),
                    ),
            )
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, _| window.focus(&this.values.focus)),
        )
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            this.values.at = Some(path.clone());
            match watch.filter(|_| event.click_count() == 2) {
                Some(watch) => this.edit_watch(watch, window, cx),
                None if event.click_count() == 1 => this
                    .debugger
                    .update(cx, |debugger, cx| debugger.toggle(&path, cx)),
                None => {}
            }
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                window.prevent_default();
                this.values.at = Some(asked.clone());
                this.open_row_menu(event.position, window, cx);
            }),
        )
        .into_any_element()
    }
}

/// A line over a group of rows.
fn title(text: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .size_full()
        .px(px(7.))
        .pt(px(4.))
        .flex()
        .items_center()
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ui.text_muted)
        .child(text.into())
}

pub(super) fn render_value(
    index: usize,
    row: &VariableRow,
    here: Option<bool>,
    ui: UiColors,
    cx: &gpui::App,
) -> Stateful<Div> {
    let base = div()
        .id(index)
        .group(GROUP)
        .size_full()
        .px(px(7.))
        .pl(px(3. + INDENT * depth(row).saturating_sub(1) as f32))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(ui::RADIUS_XS))
        .overflow_hidden()
        .whitespace_nowrap()
        .font_family(theme::code_font())
        .text_size(px(theme::TEXT_SM))
        .map(|line| match here {
            Some(true) => line.bg(ui.list_selected),
            Some(false) => line.bg(ui.list_selected_inactive),
            None if row.changed => line
                .bg(UiColors::tint(ui.warning, 0.12))
                .hover(move |line| line.bg(UiColors::tint(ui.warning, 0.2))),
            None => line.hover(move |line| line.bg(ui.hover)),
        });
    if row.more.is_some() {
        return base
            .cursor_pointer()
            .pl(px(3. + INDENT * depth(row).saturating_sub(1) as f32 + 22.))
            .font_family(theme::ui_font())
            .text_size(px(11.5))
            .text_color(ui.accent_text)
            .child(tr("Show 100 more"));
    }
    if let Some(scope) = row.scope {
        return base
            .cursor_pointer()
            .font_family(theme::ui_font())
            .child(arrow(Some(row.expanded), ui))
            .child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.text_muted)
                    .child(scope_name(scope, &row.name)),
            )
            .children(row.error.as_ref().map(|error| failed(error, ui)));
    }
    let parts = row
        .variable
        .as_ref()
        .is_some_and(|variable| variable.children.is_some());
    let line = base
        .when(parts, |line| line.cursor_pointer())
        .child(arrow(parts.then_some(row.expanded), ui))
        .children((!row.name.is_empty()).then(|| name(row, ui, cx)));
    let Some(variable) = &row.variable else {
        // A watch without a value yet, or without one at all.
        return line.children(row.error.as_ref().map(|error| failed(error, ui)));
    };
    line.children(type_name(variable, ui))
        .child(value(variable, ui, cx))
        .children(row.error.as_ref().map(|error| failed(error, ui)))
        .when(variable.value.chars().nth(40).is_some(), |line| {
            line.tooltip(ui::tooltip(cut(&variable.value), None))
        })
}

fn arrow(open: Option<bool>, ui: UiColors) -> Div {
    let place = div()
        .flex_none()
        .size(px(16.))
        .flex()
        .items_center()
        .justify_center();
    let Some(open) = open else {
        return place;
    };
    let name = match open {
        true => IconName::ChevronDown,
        false => IconName::ChevronRight,
    };
    place.child(icon(name, ui.dim).size(px(11.)))
}

fn name(row: &VariableRow, ui: UiColors, cx: &gpui::App) -> Div {
    let internal = row.variable.as_ref().is_some_and(|it| it.internal);
    let color = match internal {
        true => ui.dim,
        false => syntax(&["function", "variable"], ui.foreground, cx),
    };
    div()
        .flex_none()
        .max_w(gpui::relative(0.5))
        .truncate()
        .text_color(color)
        .child(row.name.clone())
}

fn type_name(variable: &Variable, ui: UiColors) -> Option<Div> {
    let kind = variable.type_name.as_ref().filter(|it| !it.is_empty())?;
    let kind = div()
        .flex_none()
        .max_w(gpui::relative(0.3))
        .truncate()
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.dim)
        .child(kind.clone());
    Some(kind)
}

fn value(variable: &Variable, ui: UiColors, cx: &gpui::App) -> Div {
    let color = match tone(&variable.value) {
        ValueTone::Text => syntax(&["string"], ui.success, cx),
        ValueTone::Number => syntax(&["number", "constant"], ui.accent_text, cx),
        ValueTone::Word => syntax(&["boolean", "constant", "keyword"], ui.accent_text, cx),
        ValueTone::Plain => ui.text_soft,
    };
    div()
        .flex_initial()
        .min_w_0()
        .truncate()
        .text_color(color)
        .child(in_line(&variable.value).into_owned())
}

/// Why there is no value: no alarm, the expression may be about another place.
fn failed(error: &str, ui: UiColors) -> Div {
    div()
        .flex_initial()
        .min_w_0()
        .truncate()
        .text_color(ui.text_muted)
        .child(in_line(core_words(error)).into_owned())
}

/// The color of the code theme for the first of `scopes` it knows.
fn syntax(scopes: &[&str], other: Hsla, cx: &gpui::App) -> Hsla {
    let theme = Theme::get(cx);
    let found = scopes.iter().find_map(|scope| {
        let mut known = theme.syntax.iter();
        known.find(|(name, _)| name == scope)
    });
    found.map_or(other, |(_, style)| style.color)
}

/// The debuggers' common words for a scope are said in the user's language.
fn scope_name(kind: ScopeKind, name: &str) -> String {
    let word = match (kind, name) {
        (ScopeKind::Locals, "Local" | "Locals" | "locals") => tr("Locals"),
        (ScopeKind::Arguments, "Arguments" | "Args" | "arguments") => tr("Arguments"),
        (ScopeKind::Registers, "Registers") => tr("Registers"),
        (_, "Global" | "Globals" | "globals") => tr("Globals"),
        (_, "Static" | "Statics") => tr("Statics"),
        (_, "Closure" | "Block" | "Script" | "Module") => tr(name),
        _ => {
            // `Local: total` — with the function they are of.
            let of = name.strip_prefix("Local: ");
            return of.map_or_else(|| name.into(), |of| trf("Locals: {0}", &[&of]));
        }
    };
    word.into()
}

fn cut(text: &str) -> String {
    match text.char_indices().nth(LONGEST_TOOLTIP) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}

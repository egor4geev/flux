use std::rc::Rc;

use flux_dap::{Breakpoint, BreakpointDetails, BreakpointId};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, DismissEvent, Div, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, Render, Window, div, px,
};

use crate::base::components::{self as ui, RADIUS_XS, Segments};
use crate::base::icons::{IconName, icon};
use crate::base::input::TextInput;
use crate::base::popup;
use crate::base::theme::{Theme, UiColors};
use crate::debug::Debugger;
use crate::debug::actions::{Cancel, FlipSwitch, NextControl, Save};
use crate::debug::api::{BreakpointField, BreakpointPlace};
use crate::debug::model::breakpoint_rows::name;
use crate::debug::model::breakpoint_texts::sign;
use crate::debug::ui::breakpoint_settings::BreakpointSettings;
use crate::editor::api::BreakpointEvent;
use crate::editor::{Editor, breakpoints};
use crate::i18n::tr;

/// In a window that is wide enough.
const WIDTH: f32 = 368.;

const PADDING: f32 = 12.;

/// Which side of the line they open at.
pub(crate) const SETTINGS_HEIGHT: f32 = 186.;

const BUTTON: f32 = 26.;

const FIELDS: [BreakpointField; 3] = [
    BreakpointField::Condition,
    BreakpointField::Hits,
    BreakpointField::Message,
];

/// How wide the settings are: a narrow window, or one with large letters, has less room than they ask for.
fn width(window: &Window) -> f32 {
    WIDTH.min(f32::from(window.viewport_size().width) - 2. * ui::GAP)
}

/// The text of a segment, of the empty field, and under the field.
fn words(field: BreakpointField) -> [&'static str; 3] {
    match field {
        BreakpointField::Condition => [
            tr("Condition"),
            tr("e.g. retries > 2 && failed"),
            tr("Stops only when the expression is true."),
        ],
        BreakpointField::Hits => [
            tr("Hit Count"),
            tr("e.g. >= 3 or % 10"),
            tr("Stops only on these passes: 5, >= 3, % 10."),
        ],
        BreakpointField::Message => [
            tr("Message"),
            tr("e.g. code={parsed.code}, ms={parsed.ms}"),
            tr("Prints to the debug console and doesn’t stop."),
        ],
    }
}

impl EventEmitter<DismissEvent> for BreakpointSettings {}

impl Focusable for BreakpointSettings {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl BreakpointSettings {
    /// Of the breakpoint at `place`, or of the one that would be there; `field` — the one to begin
    /// with, by default the one that is filled.
    pub(crate) fn new(
        debugger: &Entity<Debugger>,
        place: BreakpointPlace,
        field: Option<BreakpointField>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let breakpoint = debugger
            .read(cx)
            .breakpoints()
            .at(&place.path, place.line)
            .cloned();
        let details = breakpoint
            .as_ref()
            .map(|breakpoint| breakpoint.details.clone())
            .unwrap_or_default();
        let texts = [&details.condition, &details.hits, &details.message];
        let filled = texts.iter().position(|text| text.is_some());
        let field = field.unwrap_or(FIELDS[filled.unwrap_or_default()]);
        let mut index = 0;
        let inputs = texts.map(|text| {
            let placeholder = words(FIELDS[index])[1];
            index += 1;
            cx.new(|cx| {
                let mut input = TextInput::new(placeholder, cx).code();
                input.begin_with(text.as_deref().unwrap_or_default(), cx);
                input
            })
        });
        let focus = cx.focus_handle();
        let mut subscriptions = vec![
            // The frame passes the focus on to its field, on opening and after a click beside it.
            cx.on_focus(&focus, window, |this, window, cx| {
                this.focus_field(window, cx)
            }),
            cx.on_focus_out(&focus, window, |this, _, _, cx| this.save_and_close(cx)),
            // An edit may move the breakpoint meanwhile.
            cx.observe(debugger, |_, _, cx| cx.notify()),
        ];
        for input in &inputs {
            subscriptions.push(cx.observe(input, |_, _, cx| cx.notify()));
        }
        Self {
            debugger: debugger.clone(),
            place,
            id: breakpoint.as_ref().map(|breakpoint| breakpoint.id),
            field,
            inputs,
            enabled: breakpoint.is_none_or(|breakpoint| breakpoint.enabled),
            done: false,
            segments: Rc::new(Segments::default()),
            focus,
            switch_focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    /// The settings follow their line while the text is edited beside them; without the line there is
    /// nowhere to set the new breakpoint, and they close.
    pub(crate) fn stay_with_line(&mut self, editor: &Entity<Editor>, cx: &mut Context<Self>) {
        // One that is set is moved by the gutter.
        if self.id.is_some() {
            return;
        }
        let line = self.place.line;
        editor.update(cx, |editor, _| editor.watch_line(Some(line)));
        let moved = cx.subscribe(editor, |this, editor, event: &BreakpointEvent, cx| {
            if !matches!(event, BreakpointEvent::Moved) || this.done {
                return;
            }
            match editor.read(cx).watched_line() {
                Some(line) => this.place.line = line,
                None => this.cancel(cx),
            }
            cx.notify();
        });
        let editor = editor.downgrade();
        let closed = cx.on_release(move |_, cx| {
            editor.update(cx, |editor, _| editor.watch_line(None)).ok();
        });
        self._subscriptions.extend([moved, closed]);
    }

    /// Where the breakpoint is now, or would be.
    fn line(&self, cx: &App) -> usize {
        let breakpoints = self.debugger.read(cx).breakpoints();
        let set = self.id.and_then(|id| breakpoints.get(id));
        set.map_or(self.place.line, |breakpoint| breakpoint.line)
    }

    fn index(&self) -> usize {
        self.field as usize
    }

    pub(in crate::debug::ui) fn focus_field(&self, window: &mut Window, cx: &App) {
        window.focus(&self.inputs[self.index()].focus_handle(cx));
    }

    fn details(&self, cx: &App) -> BreakpointDetails {
        let text = |index: usize| {
            let text = self.inputs[index].read(cx).text();
            (!text.trim().is_empty()).then(|| text.trim().to_string())
        };
        BreakpointDetails {
            condition: text(0),
            hits: text(1),
            message: text(2),
        }
    }

    fn show(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.field = FIELDS[index];
        self.focus_field(window, cx);
        cx.notify();
    }

    /// Writes the settings down, once; the new breakpoint is set with them.
    fn save(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.done, true) {
            return;
        }
        let details = self.details(cx);
        let (id, enabled) = (self.id, self.enabled);
        let place = self.place.clone();
        self.debugger.update(cx, |debugger, cx| {
            debugger.change_breakpoints(
                |breakpoints| {
                    // Taken away meanwhile: it doesn't come back.
                    if id.is_some_and(|id| breakpoints.get(id).is_none()) {
                        return false;
                    }
                    let set = id.is_none();
                    let id = id.unwrap_or_else(|| breakpoints.set(&place.path, place.line));
                    let described = breakpoints.describe(id, details);
                    let enabled = breakpoints.enable(id, enabled);
                    set || described || enabled
                },
                cx,
            )
        });
    }

    /// ↵ and Done.
    fn confirm(&mut self, cx: &mut Context<Self>) {
        self.save(cx);
        cx.emit(DismissEvent);
    }

    /// A press beside the settings keeps what is written; a breakpoint asked for and not described
    /// isn't set.
    fn save_and_close(&mut self, cx: &mut Context<Self>) {
        if self.done {
            return;
        }
        if self.id.is_none() && self.details(cx) == BreakpointDetails::default() {
            self.done = true;
        } else {
            self.save(cx);
        }
        cx.emit(DismissEvent);
    }

    /// Esc and the cross: as it was.
    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.done = true;
        cx.emit(DismissEvent);
    }

    fn remove(&mut self, id: BreakpointId, cx: &mut Context<Self>) {
        self.done = true;
        self.debugger.update(cx, |debugger, cx| {
            debugger.change_breakpoints(|breakpoints| breakpoints.remove(id), cx)
        });
        cx.emit(DismissEvent);
    }

    fn flip(&mut self, cx: &mut Context<Self>) {
        self.enabled = !self.enabled;
        cx.notify();
    }

    fn next_control(&mut self, _: &NextControl, window: &mut Window, cx: &mut Context<Self>) {
        match self.switch_focus.is_focused(window) {
            true => self.focus_field(window, cx),
            false => window.focus(&self.switch_focus),
        }
        cx.notify();
    }

    /// The sign as it will be, the place, the cross.
    fn render_head(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let line = self.line(cx);
        let draft = Breakpoint {
            id: BreakpointId(0),
            path: self.place.path.clone(),
            line,
            enabled: self.enabled,
            details: self.details(cx),
        };
        let title = format!(
            "{} · {}:{}",
            tr("Breakpoint"),
            name(&self.place.path),
            line + 1
        );
        div()
            .flex()
            .items_center()
            .gap_2()
            .text_size(px(12.5))
            .font_weight(FontWeight::SEMIBOLD)
            .child(breakpoints::sign(sign(&draft, None), false, 1., ui))
            .child(div().flex_1().min_w_0().truncate().child(title))
            .child(
                ui::icon_button("breakpoint-settings-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(
                        tr("Close without Saving"),
                        ui::shortcut_for(&Cancel, cx),
                    ))
                    .on_click(cx.listener(|this, _, _, cx| this.cancel(cx))),
            )
    }

    /// What the field is about: a dot by those that are filled. `width` — of the settings.
    fn render_segments(&self, width: f32, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let width = (width - 2. * PADDING - 2. - 8.) / FIELDS.len() as f32;
        let parts = FIELDS.iter().zip(&self.inputs).map(|(field, input)| {
            let filled = !input.read(cx).text().trim().is_empty();
            div()
                .w(px(width))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(5.))
                .text_size(px(12.5))
                .child(words(*field)[0])
                .when(filled, |part| {
                    part.child(div().size(px(5.)).rounded_full().bg(ui.accent))
                })
                .into_any_element()
        });
        let parts: Vec<AnyElement> = parts.collect();
        let this = cx.weak_entity();
        self.segments.control(
            "breakpoint-fields",
            self.index(),
            24.,
            parts,
            move |index, window, cx| {
                this.update(cx, |this, cx| this.show(index, window, cx))
                    .ok();
            },
            ui,
        )
    }

    fn render_foot(&self, ui: UiColors, window: &Window, cx: &mut Context<Self>) -> Div {
        let switch = div()
            .track_focus(&self.switch_focus)
            .key_context("BreakpointSwitch")
            .on_action(cx.listener(|this, _: &FlipSwitch, _, cx| this.flip(cx)))
            .p(px(1.))
            .rounded_full()
            .border_1()
            .border_color(match self.switch_focus.is_focused(window) {
                true => ui.accent,
                false => gpui::transparent_black(),
            })
            .child(ui::switch("breakpoint-enabled-switch", self.enabled, ui));
        div()
            .pt(px(9.))
            .border_t_1()
            .border_color(ui.divider)
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .id("breakpoint-enabled")
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .text_color(ui.text_soft)
                    .child(switch)
                    .child(tr("Turned On"))
                    .on_click(cx.listener(|this, _, _, cx| this.flip(cx))),
            )
            .child(div().flex_1())
            .children(self.id.map(|id| {
                div()
                    .id("breakpoint-remove")
                    .size(px(BUTTON))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(RADIUS_XS))
                    .cursor_pointer()
                    .hover(move |button| button.bg(UiColors::tint(ui.error, 0.12)))
                    .child(icon(IconName::Trash, ui.error).size(px(14.)))
                    .tooltip(ui::tooltip(tr("Remove Breakpoint"), None))
                    .on_click(cx.listener(move |this, _, _, cx| this.remove(id, cx)))
            }))
            .child(
                ui::primary_button("breakpoint-done", tr("Done"), true, ui)
                    .h(px(BUTTON))
                    .on_click(cx.listener(|this, _, _, cx| this.confirm(cx))),
            )
    }
}

impl Render for BreakpointSettings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let width = width(window);
        popup::panel(ui)
            .w(px(width))
            .px(px(PADDING))
            .py(px(PADDING - 1.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .track_focus(&self.focus)
            .key_context("BreakpointSettings")
            .occlude()
            .on_action(cx.listener(|this, _: &Save, _, cx| this.confirm(cx)))
            .on_action(cx.listener(|this, _: &Cancel, _, cx| this.cancel(cx)))
            .on_action(cx.listener(Self::next_control))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.save_and_close(cx)))
            .child(self.render_head(ui, cx))
            .child(self.render_segments(width, ui, cx))
            .child(self.inputs[self.index()].clone())
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(ui.text_muted)
                    .child(words(self.field)[2]),
            )
            .child(self.render_foot(ui, window, cx))
    }
}

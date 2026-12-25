//! The card of the task: its text, the project, the agent and the mode it goes to, the button.

use gpui::prelude::*;
use gpui::{
    AnyElement, BoxShadow, Context, Div, Focusable, Hsla, SharedString, Stateful, Window, canvas,
    div, point, px,
};

use crate::agents::{self, composer::mode_role_label};
use crate::base::components::{self as ui, NoticeKind, RADIUS_MD};
use crate::base::icons::{IconName, agent_brand_icon, icon};
use crate::base::motion;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::ui::start_screen::{Sending, StartPage, Stop, display_name};
use crate::i18n::tr;

const RADIUS: f32 = 19.;
/// The field takes at least this much, so the card doesn't jump from the first line to the second.
const FIELD_HEIGHT: f32 = 72.;
const SEND_SIZE: f32 = 31.;

/// The ring of the keyboard around `element`, while it is on it.
pub(super) fn ringed<E: Styled>(element: E, on: bool, ui: UiColors) -> E {
    if !on {
        return element;
    }
    element.shadow(vec![BoxShadow {
        color: ui.focus_ring,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(2.),
    }])
}

impl StartPage {
    pub(super) fn render_card(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let focused = self.field.focus_handle(cx).is_focused(window);
        let mut shadows = vec![BoxShadow {
            color: ui.shadow.opacity(0.35),
            offset: point(px(0.), px(13.)),
            blur_radius: px(36.),
            spread_radius: px(0.),
        }];
        if focused {
            shadows.push(BoxShadow {
                color: ui.focus_ring,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(3.),
            });
        }
        let card = div()
            .id("task-card")
            .w_full()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap_2()
            .rounded(px(RADIUS))
            .bg(ui.editor)
            .border_1()
            .border_color(if focused {
                ui.focus_border
            } else {
                ui.foreground.opacity(0.16)
            })
            .shadow(shadows)
            // Anywhere on the card is the field.
            .on_click(cx.listener(|this, _, window, cx| this.focus_field(window, cx)))
            .child(
                div()
                    .min_h(px(FIELD_HEIGHT))
                    .px_2()
                    .pt_1p5()
                    .child(self.field.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(self.render_choices(window, cx))
                    .child(self.render_send(ui, cx)),
            );
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(card)
            .children(
                self.sending
                    .failure()
                    .map(|reason| ui::notice(NoticeKind::Warning, reason.clone(), ui)),
            )
    }

    /// The project, the agent, the mode. In a narrow window they shrink together, their labels cut.
    fn render_choices(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let project = self.task_project(cx);
        let label = project
            .as_deref()
            .map_or_else(|| tr("No Project").to_string(), display_name);
        let choices = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap_1()
            .child(
                self.choice(
                    Stop::Project,
                    icon(IconName::Project, ui.text_soft)
                        .size(px(16.))
                        .into_any_element(),
                    label.into(),
                    ui.text_soft,
                    tr("Project of the task"),
                    window,
                    cx,
                ),
            )
            .child(div().flex_none().w(px(1.)).h(px(15.)).bg(ui.divider));
        let Some(agent) = self.task_agent(cx) else {
            return choices.child(self.render_no_agent(window, cx));
        };
        let descriptor = agent.descriptor();
        let choices = choices.child(self.choice(
            Stop::Agent,
            agent_brand_icon(descriptor, 16., ui),
            descriptor.name.clone().into(),
            ui.text_soft,
            tr("Agent of the task"),
            window,
            cx,
        ));
        let Some(mode) = self.task_mode(&agent, cx) else {
            return choices;
        };
        let (glyph, color) = match mode.role {
            flux_agent::ModeRole::BypassPermissions => (IconName::Warning, ui.error),
            flux_agent::ModeRole::Plan => (IconName::Plan, ui.text_soft),
            _ => (IconName::Shield, ui.text_soft),
        };
        choices.child(self.choice(
            Stop::Mode,
            icon(glyph, color).size(px(16.)).into_any_element(),
            mode_role_label(mode.role, &mode.name).into(),
            color,
            tr("Permission Mode"),
            window,
            cx,
        ))
    }

    /// No agent is connected (or Flux is still looking for one): what to do instead of the choice.
    fn render_no_agent(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        if self.store.read(cx).any_enabled_agent_checking(cx) {
            return div()
                .px_2()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(tr("Looking for agents…"))
                .into_any_element();
        }
        let chip = div()
            .id("task-connect")
            .min_w_0()
            .flex()
            .items_center()
            .gap_1p5()
            .h(px(28.))
            .px_2()
            .rounded(px(RADIUS_MD))
            .text_size(px(13.))
            .text_color(ui.accent_text)
            .hover(|style| style.bg(ui.hover))
            .active(|style| style.bg(ui.pressed))
            .child(icon(IconName::Plug, ui.accent_text).size(px(16.)))
            .child(div().min_w_0().truncate().child(tr("Connect an agent…")))
            .on_click(|_, window, cx| {
                cx.stop_propagation();
                window.dispatch_action(Box::new(agents::OpenSettings), cx);
            });
        ringed(chip, self.is_on(Stop::Agent, window), ui).into_any_element()
    }

    /// The keyboard is on `stop`.
    pub(super) fn is_on(&self, stop: Stop, window: &Window) -> bool {
        self.stop == stop && self.focus.is_focused(window)
    }

    /// A choice of the card: its value and ▾; the menu opens under it.
    #[expect(clippy::too_many_arguments, reason = "the parts of one chip")]
    fn choice(
        &self,
        stop: Stop,
        glyph: AnyElement,
        label: SharedString,
        color: Hsla,
        hint: &'static str,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let (id, index) = match stop {
            Stop::Project => ("task-project", 0),
            Stop::Agent => ("task-agent", 1),
            _ => ("task-mode", 2),
        };
        let bounds = self.chips[index].clone();
        let chip = div()
            .id(id)
            .relative()
            .min_w_0()
            .flex()
            .items_center()
            .gap_1p5()
            .h(px(28.))
            .px_2()
            .rounded(px(RADIUS_MD))
            .text_size(px(13.))
            .text_color(color)
            .hover(|style| style.bg(ui.hover))
            .active(|style| style.bg(ui.pressed))
            .child(
                canvas(move |drawn, _, _| bounds.set(drawn), |_, _, _, _| ())
                    .absolute()
                    .size_full(),
            )
            .child(div().flex_none().child(glyph))
            .child(div().min_w_0().truncate().child(label))
            .child(
                icon(IconName::ChevronDown, ui.text_muted)
                    .flex_none()
                    .size(px(13.)),
            )
            .tooltip(ui::tooltip(hint, None))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.open_choice(stop, window, cx);
            }));
        ringed(chip, self.is_on(stop, window), ui)
    }

    fn render_send(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let button = div()
            .id("task-send")
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(px(SEND_SIZE))
            .rounded_full();
        if self.sending == Sending::Going {
            return button
                .bg(ui.hover)
                .child(ui::pulse_dot("task-going", 7., ui.accent))
                .tooltip(ui::tooltip(tr("Starting the chat…"), None))
                .into_any_element();
        }
        if !self.can_send(cx) {
            return button
                .bg(ui.hover)
                .child(icon(IconName::ArrowUp, ui.text_muted).size(px(16.)))
                .into_any_element();
        }
        button
            .bg(ui.accent)
            .hover(|style| style.opacity(0.9))
            .active(motion::press)
            .child(icon(IconName::ArrowUp, ui.on_accent).size(px(16.)))
            .tooltip(ui::tooltip(tr("Send"), Some("↵".into())))
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.send(cx);
            }))
            .into_any_element()
    }
}

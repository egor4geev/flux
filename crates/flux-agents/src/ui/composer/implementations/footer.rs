//! The row under the field: what to attach, the agent, the model, the mode, the context, Send.

use flux_agent::ModeRole;
use gpui::prelude::*;
use gpui::{AnyElement, Context, canvas, div, px};

use crate::model::composer::{
    FooterFit, FooterWords, effort_short, mode_label, mode_role, model_family, short_tokens,
};
use crate::ui::composer::{ChoiceLook, Composer, Picker, context_ring, mode_icon, pulse_dot};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion::{self, Appear, TransitionExt};
use flux_base::theme::{Theme, UiColors};

const HEIGHT: f32 = 31.;
const CHOICE_HEIGHT: f32 = 28.;
const TEXT: f32 = 13.;
const ICON: f32 = 15.;
/// The card's border and padding on both sides of the row.
const CARD_INSETS: f32 = 22.;
/// Before the card is measured.
const USUAL_WIDTH: f32 = 720.;

impl Composer {
    pub(in crate::ui::composer) fn render_footer(
        &self,
        has_message: bool,
        blocked: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let session = self.session.read(cx);
        let caps = *session.capabilities();
        let waits = session.waits_for_region();
        let usage = session
            .model()
            .context
            .filter(|_| !waits && caps.context_usage);
        let fit = self.footer_fit(has_message, usage.is_some(), cx);
        let ring = usage.map(|usage| {
            let (used, max) = (short_tokens(usage.used), short_tokens(usage.max));
            let words = trf("{0} / {1} tokens in the context", &[&used, &max]);
            context_ring(usage.fraction(), fit.percent, words.into(), ui)
        });
        // A message waits for the country check (it takes a moment): said where the meter is.
        let checking = waits.then(|| {
            let label = tr("Checking the country…");
            let status = div()
                .id("claude-region-wait")
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .px(px(6.))
                .text_color(ui.text_muted)
                .child(pulse_dot("claude-region-wait-dot", ui))
                // In a narrow card the dot says it, the tooltip tells.
                .when(fit.effort, |status| status.child(label))
                .when(!fit.effort, |status| {
                    status.tooltip(ui::tooltip(label, None))
                });
            Appear::fade().apply("claude-region-wait-appear", status)
        });
        let attach = caps.images.then(|| {
            self.render_choice(
                ChoiceLook {
                    picker: Picker::Attach,
                    glyph: Some((IconName::Paperclip, ui.text_soft)),
                    label: None,
                    color: ui.text_soft,
                    tint: None,
                    chevron: false,
                    tooltip: tr("Attach pictures or files").into(),
                    keys: None,
                    shrinks: false,
                },
                ui,
                cx,
            )
        });
        div()
            .h(px(HEIGHT))
            .flex()
            .items_center()
            .gap(px(1.))
            .text_size(px(TEXT))
            .children(attach)
            .children(self.render_board_recall(fit, ui, cx))
            .children(self.render_agent_choice(fit, ui, cx))
            .child(self.render_model_choice(fit, ui, cx))
            .children(self.render_mode_choice(fit, ui, cx))
            .child(div().flex_1())
            .children(checking)
            .children(ring)
            .child(self.render_send(ui, has_message, blocked, cx))
    }

    /// Recall button shown when the chat's board is dismissed (`Placement::Hidden`, part 1.6),
    /// with a bouncing accent dot while unseen updates wait on the board.
    fn render_board_recall(
        &self,
        fit: FooterFit,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let has_news = self.board_recall?;
        let on_show = self.on_show_board.clone();
        let show_label = fit.model
            && self
                .card_bounds
                .is_none_or(|card| f32::from(card.size.width) >= 420.);
        let tip = ui::tooltip(
            tr("Show board"),
            ui::shortcut_for(&flux_board::actions::ToggleBoard, cx),
        );
        let dot = div()
            .absolute()
            .left(px(19.))
            .top(px(3.))
            .size(px(7.))
            .rounded_full()
            .bg(ui.accent)
            .border_1()
            .border_color(ui.editor)
            .with_transition(
                gpui::SharedString::from(format!(
                    "claude-board-recall-news-{}",
                    cx.entity_id().as_u64()
                )),
                if has_news { 1.0_f32 } else { 0.0_f32 },
                motion::BOUNCE,
                |dot, t| dot.opacity(t),
            );
        Some(
            div()
                .id(("claude-board-recall", cx.entity_id()))
                .relative()
                .h(px(CHOICE_HEIGHT))
                .px(px(if show_label { 7. } else { 6.5 }))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .rounded(px(RADIUS_SM))
                .text_color(ui.accent_text)
                .whitespace_nowrap()
                .cursor_pointer()
                .hover(move |style| style.bg(ui.hover))
                .active(motion::press)
                .tooltip(tip)
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    if let Some(cb) = &on_show {
                        cb(window, cx);
                    }
                })
                .child(flux_base::icons::glyph(
                    IconName::Board,
                    ui.accent_text,
                    ICON,
                ))
                .when(show_label, |btn| btn.child(tr("Board")))
                .child(dot)
                .into_any_element(),
        )
    }

    /// The agent can be switched before the chat starts; with one connected there is nothing to
    /// switch to.
    fn offers_agents(&self, cx: &Context<Self>) -> bool {
        let session = self.session.read(cx);
        session.is_draft()
            && crate::connected_factories(cx)
                .iter()
                .any(|factory| factory.descriptor().id != *session.agent_id())
    }

    fn footer_fit(&self, has_message: bool, percent: bool, cx: &Context<Self>) -> FooterFit {
        let session = self.session.read(cx);
        let model = session.model();
        let modes = &model.info.available_modes;
        let mode = self.shown_mode(cx);
        let name = self.model_name(&model.models, cx);
        let (stop, send) = self.shown_buttons(has_message, cx);
        let words = FooterWords {
            agent: self
                .offers_agents(cx)
                .then(|| session.descriptor().name.chars().count()),
            model: name.chars().count(),
            family: model_family(&name).chars().count(),
            effort: self
                .effort_name(cx)
                .map_or(0, |effort| effort.chars().count()),
            mode: (!modes.is_empty()).then(|| mode_label(modes, &mode).chars().count()),
            danger: mode_role(modes, &mode) == ModeRole::BypassPermissions,
            percent,
            buttons: usize::from(stop) + usize::from(send),
        };
        let width = self
            .card_bounds
            .map_or(USUAL_WIDTH, |card| card.size.width.into());
        // Reserve horizontal space for the "Board" recall button when shown.
        let board_reserve = if self.board_recall.is_some() {
            if width >= 420. { 78. } else { 30. }
        } else {
            0.
        };
        FooterFit::new((width - CARD_INSETS - board_reserve).max(0.), &words)
    }

    /// The effort of the session, where its model has levels.
    fn effort_name(&self, cx: &Context<Self>) -> Option<String> {
        let models = &self.session.read(cx).model().models;
        let efforts = &self.current_model(models, cx)?.efforts;
        let effort = self.shown_effort(cx).filter(|_| !efforts.is_empty())?;
        Some(effort_short(&effort, efforts))
    }

    fn render_agent_choice(
        &self,
        fit: FooterFit,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.offers_agents(cx) {
            return None;
        }
        let agent = self.session.read(cx).descriptor().clone();
        let look = ChoiceLook {
            picker: Picker::Agent,
            glyph: Some((
                flux_base::icons::agent_icon_name(&agent.icon),
                flux_base::icons::agent_brand_color(&agent, ui),
            )),
            label: fit.agent.then(|| agent.name.clone().into()),
            color: ui.text_soft,
            tint: None,
            chevron: fit.chevrons,
            tooltip: tr("Switch Agent").into(),
            keys: None,
            shrinks: false,
        };
        Some(self.render_choice(look, ui, cx))
    }

    /// The model and the effort, one button. In a started chat it carries the agent's mark.
    fn render_model_choice(
        &self,
        fit: FooterFit,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let session = self.session.read(cx);
        let agent = session.descriptor();
        let glyph = (!self.offers_agents(cx)).then(|| {
            (
                flux_base::icons::agent_icon_name(&agent.icon),
                flux_base::icons::agent_brand_color(agent, ui),
            )
        });
        let name = self.model_name(&session.model().models, cx);
        let effort = self.effort_name(cx);
        let full = match &effort {
            Some(effort) => format!("{name} · {effort}"),
            None => name.clone(),
        };
        let shown = if fit.version {
            name.as_str()
        } else {
            model_family(&name)
        };
        let label = match effort.filter(|_| fit.effort) {
            Some(effort) => format!("{shown} · {effort}"),
            None => shown.to_string(),
        };
        // What the row had to cut, the tooltip says.
        let tooltip = if fit.model && label == full {
            tr("Model and effort").into()
        } else {
            format!("{} · {full}", tr("Model and effort")).into()
        };
        // Without its name the button has at least an icon.
        let glyph = glyph.or((!fit.model).then_some((IconName::Sparkle, ui.text_soft)));
        let look = ChoiceLook {
            picker: Picker::Model,
            glyph,
            label: fit.model.then(|| label.into()),
            color: ui.text_soft,
            tint: None,
            chevron: fit.chevrons,
            tooltip,
            keys: None,
            shrinks: true,
        };
        self.render_choice(look, ui, cx)
    }

    fn render_mode_choice(
        &self,
        fit: FooterFit,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modes = &self.session.read(cx).model().info.available_modes;
        if modes.is_empty() {
            return None;
        }
        let mode = self.shown_mode(cx);
        let (role, label) = (mode_role(modes, &mode), mode_label(modes, &mode));
        let (glyph, color) = mode_icon(role, ui);
        // Bypass permissions stays in sight as long as it is on.
        let danger = role == ModeRole::BypassPermissions;
        let look = ChoiceLook {
            picker: Picker::Mode,
            glyph: Some((glyph, color)),
            label: fit.mode.then(|| label.clone().into()),
            color,
            tint: danger.then(|| UiColors::tint(ui.error, 0.12)),
            chevron: fit.chevrons,
            tooltip: format!("{} · {label}", tr("Permission Mode")).into(),
            keys: Some(
                flux_base::keymap::shortcut("claude_composer::CycleMode", "shift-tab").into(),
            ),
            shrinks: !danger,
        };
        Some(self.render_choice(look, ui, cx))
    }

    /// A button of the row; its menu opens above it.
    fn render_choice(&self, look: ChoiceLook, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let picker = look.picker;
        let this = cx.entity().downgrade();
        let open = self.menu.as_ref().is_some_and(|open| open.picker == picker);
        let id = match picker {
            Picker::Attach => "claude-attach",
            Picker::Agent => "claude-agent-picker",
            Picker::Model => "claude-model",
            Picker::Mode => "claude-mode",
        };
        // Its backdrop crossfades as its menu opens and closes.
        let backdrop = match look.tint {
            _ if open => ui.pressed,
            Some(tint) => tint,
            None => gpui::transparent_black(),
        };
        div()
            .id(id)
            .relative()
            .h(px(CHOICE_HEIGHT))
            .px(px(if look.label.is_some() { 7. } else { 6.5 }))
            .flex()
            .map(|button| match look.shrinks {
                true => button.min_w_0(),
                false => button.flex_none(),
            })
            .items_center()
            .gap(px(6.))
            .rounded(px(RADIUS_SM))
            .text_color(look.color)
            .whitespace_nowrap()
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .active(motion::press)
            .tooltip(ui::tooltip(look.tooltip, look.keys))
            // Before the press closes the menu: a click on its own button must not open it again.
            .capture_any_mouse_down(cx.listener(|this, _, _, _| {
                this.menu_pressed = this.menu.as_ref().map(|open| open.picker);
            }))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.toggle_menu(picker, window, cx)
            }))
            .children(
                look.glyph
                    .map(|(name, color)| flux_base::icons::glyph(name, color, ICON)),
            )
            .children(
                look.label
                    .map(|label| div().min_w_0().truncate().child(label)),
            )
            .when(look.chevron, |button| {
                button.child(
                    icon(IconName::ChevronDown, ui.text_muted)
                        .size(px(11.))
                        .flex_none(),
                )
            })
            .child(
                canvas(
                    move |bounds, _, cx| {
                        this.update(cx, |this, _| {
                            this.picker_bounds.insert(picker, bounds);
                        })
                        .ok();
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .with_transition(
                gpui::ElementId::NamedChild(Box::new(id.into()), "open".into()),
                backdrop,
                motion::FADE,
                |button, backdrop| button.bg(backdrop),
            )
            .into_any_element()
    }
}

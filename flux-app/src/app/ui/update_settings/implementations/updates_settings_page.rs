use flux_update::Channel;
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, Hsla, IntoElement, Render, Window, div, img, px,
};

use crate::app::ui::update_settings::{
    STATE, UpdatesSettingsPage, channel_label, params, show_notes,
};
use crate::app::updates::{self, Outcome, Status, Updates};
use crate::base::components as ui;
use crate::base::icons;
use crate::base::params::{Line, ParamList, Section, card, column, note, place};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};

/// The logo beside the version.
const LOGO: f32 = 50.;

impl UpdatesSettingsPage {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let updates = updates::updates(cx);
        let subscription = updates
            .as_ref()
            .map(|updates| cx.observe(updates, |_, _, cx| cx.notify()));
        Self {
            updates,
            _subscription: subscription,
        }
    }

    /// This version, what is known of the next one and what to do about it.
    fn render_state(&self, cx: &Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let version = flux_update::current_version();
        let name = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_size(px(theme::TEXT_LG))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("Flux {version}")),
            )
            .child(ui::tag(channel_label(Channel::of(&version)), ui));
        let updates = self.updates.as_ref().map(|updates| updates.read(cx));
        let status = updates.map(Updates::status);
        let words = div()
            .flex_1()
            .min_w(px(220.))
            .flex()
            .flex_col()
            .gap_1()
            .child(name)
            .children(status.as_ref().map(|status| {
                let color = status_color(status, ui);
                state_line(status.text(), color, ui)
            }))
            .children(updates.map(|updates| {
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(last_checked(updates))
            }));
        let percent = match &status {
            Some(Status::Downloading { percent, .. }) => Some(*percent),
            _ => None,
        };
        let row = div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(14.))
            .child(
                img(icons::LOGO)
                    .flex_none()
                    .size(px(LOGO))
                    .rounded(px(LOGO * 0.25)),
            )
            .child(words)
            .children(status.map(|status| self.render_buttons(&status, cx)));
        div()
            .relative()
            .w_full()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(place(STATE))
            .child(row)
            .children(percent.map(|percent| ui::meter(percent as f32 / 100., ui.accent, ui)))
            .into_any_element()
    }

    /// Check Now, then what goes with the state; the main thing last.
    fn render_buttons(&self, status: &Status, cx: &Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let free = !status.busy();
        let check = ui::text_button("updates-check-now", tr("Check Now"), false, ui);
        let check = ui::available(check, free).when(free, |button| {
            button.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                if let Some(updates) = &this.updates {
                    updates.update(cx, |updates, cx| updates.check_now(cx));
                }
            }))
        });
        let row = div()
            .ml_auto()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(check);
        match status {
            Status::Found { skipped, .. } => row
                .child(
                    ui::text_button("updates-whats-new", tr("What's New"), false, ui).on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.show_found_notes(window, cx)
                        }),
                    ),
                )
                .when(!skipped, |row| {
                    row.child(
                        ui::text_button("updates-skip", tr("Skip"), false, ui)
                            .on_click(|_, _, cx| updates::skip_update(cx)),
                    )
                })
                .child(
                    ui::primary_button("updates-install", tr("Update and Restart"), true, ui)
                        .on_click(|_, _, cx| updates::install_update(cx)),
                ),
            Status::Downloading { .. } => row.child(
                ui::text_button("updates-cancel", tr("Cancel"), false, ui)
                    .on_click(|_, _, cx| updates::cancel_update(cx)),
            ),
            Status::Ready(_) => row.child(
                ui::primary_button("updates-restart", tr("Restart Now"), true, ui)
                    .on_click(|_, _, cx| updates::restart_to_update(cx)),
            ),
            _ => row,
        }
        .into_any_element()
    }

    /// The notes of the version found take the place of Settings.
    fn show_found_notes(&self, window: &mut Window, cx: &mut Context<Self>) {
        let outcome = self
            .updates
            .as_ref()
            .and_then(|updates| updates.read(cx).outcome().cloned());
        if let Some(Outcome::Found(manifest)) = outcome {
            show_notes(manifest, window, cx);
        }
    }
}

impl Render for UpdatesSettingsPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let version = flux_update::current_version();
        let news = Line::new(trf(
            "What's New in Flux {0}",
            &[&format!("{}.{}", version.major, version.minor)],
        ))
        .hint(tr("The main things of this version, on one page"))
        .control(
            ui::text_button("updates-news", tr("Open"), false, ui).on_click(|_, window, cx| {
                window.dispatch_action(Box::new(crate::welcome::ShowWhatsNew), cx)
            }),
        );
        column()
            .child(card([self.render_state(cx)], ui))
            .child(ParamList::new(params(cx)).under(
                tr("Update Channel"),
                note(
                    tr(
                        "A build of a beta starts on the Beta channel. Switching to Stable waits for the next stable version.",
                    ),
                    ui,
                ),
            ))
            .child(Section::new(tr("Releases")).child(card([news], ui)))
    }
}

/// A state in words: a dot in its color, then the text, as long as it takes.
fn state_line(text: String, color: Hsla, ui: UiColors) -> impl IntoElement {
    div()
        .flex()
        .items_start()
        .gap(px(7.))
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .child(
            div()
                .flex_none()
                .mt(px(6.5))
                .size(px(7.))
                .rounded_full()
                .bg(color),
        )
        .child(div().flex_1().min_w_0().child(text))
}

fn status_color(status: &Status, ui: UiColors) -> Hsla {
    match status {
        Status::Waiting => ui.dim,
        Status::Checking | Status::Downloading { .. } | Status::Preparing(_) => ui.accent,
        Status::Latest | Status::Ready(_) => ui.success,
        Status::Found { .. } | Status::Failed(_) => ui.warning,
    }
}

fn last_checked(updates: &Updates) -> String {
    let Some(time) = updates.last_check() else {
        return tr("Not checked yet").to_string();
    };
    let now = crate::git::push_dialog::now_seconds();
    if now - (time as i64) < 60 {
        return tr("Last checked just now").to_string();
    }
    let ago = crate::git::push_dialog::age(now, time as i64);
    trf("Last checked {0} ago", &[&ago])
}

use flux_base::membership::{self, Membership, MembershipError};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, IntoElement, Render, SharedString, Stateful, Window, div, px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::links::open_url;
use crate::base::params::{self, Item, Line, Section as Part, by_tab, card};
use crate::base::sheet;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::actions::ConfirmMembership;
use crate::frame::model::membership::{
    Operation, Screen, confirmed_on, countdown, explain, masked, price_line, role_name,
};
use crate::frame::ui::membership::{MembershipCard, PLACE, role_sign};
use crate::i18n::{tr, trf};

/// Where the people sign up for the beta.
const SIGN_UP: &str = "https://fluxeditor.tech/download";

const FIELD_WIDTH: f32 = 360.;

const CODE_WIDTH: f32 = 160.;

/// The tile with the sign of the status.
const TILE: f32 = 36.;

/// The space around what the card holds: the one of the rows of the page's other cards.
const PADDING: f32 = 14.;

impl MembershipCard {
    /// What went wrong with `operation`, for the field it is about.
    fn error(&self, operation: Operation, cx: &Context<Self>) -> Option<MembershipError> {
        let (failed, error) = self.flow.read(cx).failed()?;
        (failed == operation).then_some(error)
    }

    fn render_address(&self, ui: UiColors, cx: &Context<Self>) -> Div {
        let renewing = membership::current(cx).is_some();
        let failed = self.error(Operation::Request, cx);
        let about_access = failed == Some(MembershipError::InvalidAccessCode);
        let said = failed.map(|error| SharedString::from(explain(Operation::Request, error)));
        let (email_error, access_error) = match about_access {
            true => (None, said),
            false => (said, None),
        };
        let lead = match renewing {
            true => tr("Confirm the email once more: the status comes as the server has it now."),
            false => tr(
                "Confirm the email you signed up for the beta with: the status will appear here and in the status bar.",
            ),
        };
        let unfolded = self.with_access_code;
        let toggle = params::link(
            "membership-access",
            tr("I have an access code from a friend"),
            ui,
        )
        // The arrow goes before the words.
        .flex()
        .flex_row_reverse()
        .items_center()
        .gap_1()
        .rounded(px(ui::RADIUS_XS))
        .child(
            icon(
                match unfolded {
                    true => IconName::ChevronDown,
                    false => IconName::ChevronRight,
                },
                ui.accent_text,
            )
            .size(px(12.)),
        );
        let toggle = by_tab(toggle, ui).when(self.busy.is_none(), |toggle| {
            toggle.on_click(cx.listener(|this, _, window, cx| this.toggle_access_code(window, cx)))
        });
        content()
            .child(text(lead, ui))
            .child(self.field("membership-email", cx).child(sheet::field(
                tr("Email"),
                self.fields.email.clone(),
                email_error,
                ui,
            )))
            .when(failed == Some(MembershipError::UnknownAddress), |content| {
                let link = params::link("membership-sign-up", tr("Sign up on the site"), ui)
                    .rounded(px(ui::RADIUS_XS))
                    .on_click(|_, _, cx| open_url(SIGN_UP, cx));
                content.child(div().flex().child(by_tab(link, ui)))
            })
            .child(div().flex().child(toggle))
            .when(unfolded, |content| {
                content.child(self.field("membership-access-code", cx).child(sheet::field(
                    tr("Access code"),
                    self.fields.access_code.clone(),
                    access_error,
                    ui,
                )))
            })
            .child(self.address_buttons(renewing, ui, cx))
    }

    fn address_buttons(&self, renewing: bool, ui: UiColors, cx: &Context<Self>) -> Div {
        let email = self.fields.email.read(cx).text();
        let wait = self.flow.read(cx).wait_for(&email);
        let label = match wait {
            Some(left) => trf("Get a code in {0}", &[&countdown(left)]),
            None => tr("Get Code").to_string(),
        };
        let ready = wait.is_none() && !email.trim().is_empty();
        buttons()
            .child(self.main_button(Operation::Request, label, ready, ui, cx))
            .when(renewing, |row| {
                let cancel = ui::text_button("membership-cancel", tr("Cancel"), false, ui);
                row.child(self.side_button(cancel, true, ui, cx, |this, _, cx| {
                    this.flow.update(cx, |flow, cx| flow.keep_status(cx))
                }))
            })
    }

    fn render_code(&self, ui: UiColors, cx: &Context<Self>) -> Div {
        let flow = self.flow.read(cx);
        let hint = masked(flow.sent_to());
        let said = match (flow.code_expired(), flow.sent_again()) {
            (true, _) => tr("The code from the email is out of date. Send a new one.").to_string(),
            (_, true) => trf("A new email is on its way to {0}", &[&hint]),
            _ => trf("An email is on its way to {0}", &[&hint]),
        };
        // What the server said of either button goes under the only field there is.
        let failed = flow
            .failed()
            .map(|(operation, error)| SharedString::from(explain(operation, error)));
        let wait = flow.wait_for(flow.email());
        let again = match wait {
            Some(left) => trf("Send again in {0}", &[&countdown(left)]),
            None => tr("Send Again").to_string(),
        };
        let again = match self.busy {
            Some(Operation::Request) => {
                ui::busy_button("membership-again", Some(again.into()), false, ui)
                    .into_any_element()
            }
            _ => {
                let button = ui::text_button("membership-again", again, false, ui);
                self.side_button(button, wait.is_none(), ui, cx, |this, window, cx| {
                    this.send_again(window, cx)
                })
            }
        };
        let other = ui::text_button("membership-other", tr("Another Email"), false, ui);
        let other = self.side_button(other, true, ui, cx, |this, _, cx| {
            this.flow.update(cx, |flow, cx| flow.other_address(cx))
        });
        let ready = !self.fields.code.read(cx).text().trim().is_empty();
        content()
            .child(text(said, ui))
            .child(self.field("membership-code", cx).child(sheet::field(
                tr("Six digits from the email"),
                div().w(px(CODE_WIDTH)).child(self.fields.code.clone()),
                failed,
                ui,
            )))
            .child(
                buttons()
                    .child(self.main_button(
                        Operation::Confirm,
                        tr("Confirm").to_string(),
                        ready,
                        ui,
                        cx,
                    ))
                    .child(again)
                    .child(other),
            )
    }

    fn render_status(&self, member: &Membership, ui: UiColors, cx: &Context<Self>) -> Line {
        let (sign, tone) = role_sign(member.role, ui);
        let tile = div()
            .size(px(TILE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(ui::RADIUS_MD))
            .bg(UiColors::tint(tone, 0.14))
            .child(icon(sign, tone).size(px(18.)));
        let error = self
            .error(Operation::Unlink, cx)
            .map(|error| explain(Operation::Unlink, error));
        let facts = div()
            .flex()
            .flex_col()
            .child(format!(
                "{} · {}",
                masked(&member.email_hint),
                confirmed_on(member)
            ))
            .children(price_line(member))
            .children(error.map(|error| div().text_color(ui.error).child(error)));
        // In a tiny window the card is narrower than a label.
        let refresh = ui::text_button("membership-renew", tr("Refresh Status"), false, ui)
            .max_w_full()
            .truncate();
        let refresh = self.side_button(refresh, true, ui, cx, |this, _, cx| {
            this.flow.update(cx, |flow, cx| flow.renew(cx))
        });
        let unlink = match self.busy {
            Some(Operation::Unlink) => {
                let label = Some(tr("Unlink").into());
                ui::busy_button("membership-unlink", label, false, ui).into_any_element()
            }
            _ => {
                let button = ui::text_button("membership-unlink", tr("Unlink"), false, ui)
                    .max_w_full()
                    .truncate();
                self.side_button(button, true, ui, cx, |this, window, cx| {
                    this.ask_to_unlink(window, cx)
                })
            }
        };
        Line::new(role_name(member))
            .strong()
            .tile(tile, TILE)
            .hint(facts)
            .control(buttons().child(refresh).child(unlink))
            .place(PLACE)
    }

    /// Fields where ↵ does what the main button does.
    fn field(&self, id: &'static str, cx: &Context<Self>) -> Stateful<Div> {
        div()
            .id(id)
            .w(px(FIELD_WIDTH))
            .max_w_full()
            .key_context("MembershipField")
            .on_action(cx.listener(|this, _: &ConfirmMembership, window, cx| {
                this.submit(window, cx);
            }))
    }

    /// The accent button that begins `operation`.
    fn main_button(
        &self,
        operation: Operation,
        label: String,
        ready: bool,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> AnyElement {
        if self.busy == Some(operation) {
            return ui::busy_button("membership-main", Some(label.into()), true, ui)
                .into_any_element();
        }
        let ready = ready && self.busy.is_none();
        let button = ui::primary_button("membership-main", label, ready, ui);
        match ready {
            true => by_tab(button, ui)
                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                .into_any_element(),
            false => button.into_any_element(),
        }
    }

    /// A quiet button; none of them works while something is on its way.
    fn side_button(
        &self,
        button: Stateful<Div>,
        ready: bool,
        ui: UiColors,
        cx: &Context<Self>,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        if !ready || self.busy.is_some() {
            return ui::available(button, false).into_any_element();
        }
        let button = by_tab(button, ui)
            .on_click(cx.listener(move |this, _, window, cx| press(this, window, cx)));
        ui::available(button, true).into_any_element()
    }
}

fn content() -> Div {
    div()
        .w_full()
        .px(px(PADDING))
        .py(px(12.))
        .flex()
        .flex_col()
        .gap(px(10.))
}

fn buttons() -> Div {
    div().flex().flex_wrap().items_center().gap_2()
}

fn text(text: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .text_size(px(theme::TEXT_SM))
        .line_height(px(18.))
        .text_color(ui.text_soft)
        .child(text.into())
}

impl Render for MembershipCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let placed = |content: Div| {
            let place = params::place(PLACE);
            Item::from(
                div()
                    .relative()
                    .w_full()
                    .child(place)
                    .child(content)
                    .into_any_element(),
            )
        };
        let member = membership::current(cx);
        let (row, note) = match (self.screen, &member) {
            (Screen::Status, Some(member)) => {
                (Item::from(self.render_status(member, ui, cx)), None)
            }
            (Screen::Code, _) => (placed(self.render_code(ui, cx)), Some(privacy())),
            _ => (placed(self.render_address(ui, cx)), Some(privacy())),
        };
        div().track_focus(&self.focus_handle).w_full().child(
            Part::new(tr("Status in Flux"))
                .child(card([row], ui))
                .children(note.map(|note| params::note(note, ui))),
        )
    }
}

fn privacy() -> &'static str {
    tr(
        "The email goes only to fluxeditor.tech, to send the code. This computer keeps its shortened form.",
    )
}

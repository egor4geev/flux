use std::time::{Duration, Instant};

use flux_base::membership::{self, MembershipError};
use gpui::{App, AppContext as _, Context, Entity, Global, Task};

use crate::frame::model::membership::{Activation, MembershipFlow, Operation, Screen, SharedFlow};

impl Global for SharedFlow {}

impl MembershipFlow {
    /// The one of the app, made when Settings first ask for it.
    pub(in crate::frame) fn global(cx: &mut App) -> Entity<Self> {
        if let Some(flow) = cx.try_global::<SharedFlow>() {
            return flow.0.clone();
        }
        let flow = cx.new(|_| Self {
            activation: Activation::default(),
            _operation: Task::ready(()),
            _clock: Task::ready(()),
        });
        cx.set_global(SharedFlow(flow.clone()));
        flow
    }

    pub(in crate::frame) fn screen(&self, cx: &App) -> Screen {
        self.activation.screen(membership::current(cx).is_some())
    }

    pub(in crate::frame) fn email(&self) -> &str {
        &self.activation.email
    }

    /// The address and the friend's code the fields begin with ([`Activation::typed`]).
    pub(in crate::frame) fn typed(&self, cx: &App) -> (String, String) {
        self.activation.typed(membership::current(cx).is_some())
    }

    /// The address the code went to, with its letters hidden.
    pub(in crate::frame) fn sent_to(&self) -> &str {
        let sent = self.activation.sent.as_ref();
        sent.map_or("", |sent| sent.hint.as_str())
    }

    /// The code on the screen is not the first one asked for.
    pub(in crate::frame) fn sent_again(&self) -> bool {
        self.activation.sent.as_ref().is_some_and(|sent| sent.again)
    }

    pub(in crate::frame) fn busy(&self) -> Option<Operation> {
        self.activation.busy
    }

    pub(in crate::frame) fn failed(&self) -> Option<(Operation, MembershipError)> {
        self.activation.failed
    }

    /// How long the server lets no email be asked for to `email`.
    pub(in crate::frame) fn wait_for(&self, email: &str) -> Option<Duration> {
        self.activation.wait_for(email, Instant::now())
    }

    pub(in crate::frame) fn code_expired(&self) -> bool {
        self.activation.expired(Instant::now())
    }

    /// Asks for a code to `email`; `access_code` — a friend's.
    pub(in crate::frame) fn request(
        &mut self,
        email: String,
        access_code: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let now = Instant::now();
        let begun = self
            .activation
            .begin_request(&email, access_code.as_deref(), now);
        if !begun {
            return;
        }
        let answer = membership::request_code(email, access_code, cx);
        self._operation = cx.spawn(async move |this, cx| {
            let answer = answer.await;
            this.update(cx, |this, cx| {
                this.activation.requested(answer, Instant::now());
                this.changed(cx);
            })
            .ok();
        });
        cx.notify();
    }

    /// The email again, to the same address.
    pub(in crate::frame) fn request_again(&mut self, cx: &mut Context<Self>) {
        let (email, access_code) = (
            self.activation.email.clone(),
            self.activation.access_code.clone(),
        );
        self.request(email, access_code, cx);
    }

    pub(in crate::frame) fn confirm(&mut self, code: String, cx: &mut Context<Self>) {
        if !self.activation.begin(Operation::Confirm) {
            return;
        }
        let answer = membership::confirm(self.activation.email.clone(), code, cx);
        self._operation = cx.spawn(async move |this, cx| {
            let answer = answer.await;
            this.update(cx, |this, cx| {
                this.activation.confirmed(answer);
                this.changed(cx);
            })
            .ok();
        });
        cx.notify();
    }

    pub(in crate::frame) fn unlink(&mut self, cx: &mut Context<Self>) {
        if !self.activation.begin(Operation::Unlink) {
            return;
        }
        let answer = membership::unlink(cx);
        self._operation = cx.spawn(async move |this, cx| {
            let answer = answer.await;
            this.update(cx, |this, cx| {
                this.activation.unlinked(answer);
                this.changed(cx);
            })
            .ok();
        });
        cx.notify();
    }

    pub(in crate::frame) fn other_address(&mut self, cx: &mut Context<Self>) {
        self.activation.other_address();
        self.changed(cx);
    }

    pub(in crate::frame) fn renew(&mut self, cx: &mut Context<Self>) {
        self.activation.renew();
        self.changed(cx);
    }

    pub(in crate::frame) fn keep_status(&mut self, cx: &mut Context<Self>) {
        self.activation.keep_status();
        self.changed(cx);
    }

    /// The person types: what was wrong is no longer said.
    pub(in crate::frame) fn edited(&mut self, cx: &mut Context<Self>) {
        if self.activation.edited() {
            cx.notify();
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self._clock = cx.spawn(async move |this, cx| {
            loop {
                let next = this.read_with(cx, |this, _| this.activation.next_tick(Instant::now()));
                let Ok(Some(next)) = next else { break };
                cx.background_executor().timer(next).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        cx.notify();
    }
}

//! A failed test goes to the agent: with one click, or from the card that shows what goes. The
//! panel gathers it; which chat takes it, the window knows ([`RunPanelEvent::SendToAgent`]).

use flux_run::{FailureSnapshot, TestId, TestStatus};
use gpui::{Context, EntityId, ScrollHandle, Subscription, Task, Window};

use crate::base::telemetry::{self, Metric};
use crate::run::api::{AgentTarget, RunPanelEvent, TestMessage, TestReceiver};
use crate::run::model::tabs::RunTab;
use crate::run::ui::panel::{FailureCard, RunPanel, SentTest};

impl RunPanel {
    /// The chat a failed test of this run went to.
    pub(in crate::run::ui::panel) fn chat_of(
        &self,
        tab: &RunTab,
        test: &TestId,
    ) -> Option<EntityId> {
        let sent = self.handoff.sent.iter().rev();
        sent.filter(|sent| sent.run == tab.started_at)
            .find(|sent| sent.tab == tab.id && sent.test == *test)
            .map(|sent| sent.chat)
    }

    pub(in crate::run::ui::panel) fn is_sending(&self, id: u64, test: &TestId) -> bool {
        let sending = self.handoff.sending.as_ref();
        sending.is_some_and(|(tab, sent, _)| *tab == id && sent == test)
    }

    /// Reads the code of the test, so it goes off the UI thread.
    fn gather(&self, id: u64, test: &TestId, cx: &Context<Self>) -> Option<Task<FailureSnapshot>> {
        let run = self.tabs.get(id)?.tests.as_ref()?;
        if run.status(test) != Some(TestStatus::Failed) {
            return None;
        }
        let (root, failure) = (self.root.clone()?, run.failure(test));
        let gathering = async move { flux_run::failure_snapshot(&failure, &root) };
        Some(cx.background_executor().spawn(gathering))
    }

    /// One click: the test goes to the current chat, or to a new one if there is none.
    pub(in crate::run::ui::panel) fn send_failed(
        &mut self,
        id: u64,
        test: TestId,
        cx: &mut Context<Self>,
    ) {
        if self.is_sending(id, &test) {
            return;
        }
        let Some(gathering) = self.gather(id, &test, cx) else {
            return;
        };
        let sent = test.clone();
        let sending = cx.spawn(async move |this, cx| {
            let snapshot = gathering.await;
            this.update(cx, |this, cx| {
                this.handoff.sending = None;
                this.hand_over(id, sent, snapshot, TestReceiver::Current, cx);
            })
            .ok();
        });
        self.handoff.sending = Some((id, test, sending));
        cx.notify();
    }

    fn hand_over(
        &mut self,
        tab: u64,
        test: TestId,
        snapshot: FailureSnapshot,
        to: TestReceiver,
        cx: &mut Context<Self>,
    ) {
        cx.emit(RunPanelEvent::SendToAgent(Box::new(TestMessage {
            tab,
            test,
            snapshot: snapshot.text,
            to,
        })));
        cx.notify();
    }

    /// The card over the output of a failed test.
    pub(in crate::run::ui::panel) fn open_card(
        &mut self,
        id: u64,
        test: TestId,
        cx: &mut Context<Self>,
    ) {
        let (Some(gathering), Some(tab)) = (self.gather(id, &test, cx), self.tabs.get(id)) else {
            return;
        };
        let run = tab.started_at;
        cx.emit(RunPanelEvent::AskAgent);
        let making = cx.spawn(async move |this, cx| {
            let snapshot = gathering.await;
            this.update(cx, |this, cx| {
                if let Some(card) = &mut this.handoff.card {
                    card.snapshot = Some(snapshot);
                    cx.notify();
                }
            })
            .ok();
        });
        self.handoff.card = Some(FailureCard {
            tab: id,
            test,
            run,
            snapshot: None,
            _making: making,
            scroll: ScrollHandle::new(),
        });
        cx.notify();
    }

    /// The card is there while its test is on the screen and has the result it is about.
    pub(in crate::run::ui::panel) fn card(&self) -> Option<&FailureCard> {
        let card = self.handoff.card.as_ref()?;
        let tab = self.tabs.active()?;
        if tab.id != card.tab || tab.started_at != card.run {
            return None;
        }
        let run = tab.tests.as_ref()?;
        let failed = run.status(&card.test) == Some(TestStatus::Failed);
        (failed && tab.shown.as_ref() == Some(&card.test) && self.shows_output()).then_some(card)
    }

    pub(in crate::run::ui::panel) fn send_card(&mut self, new_chat: bool, cx: &mut Context<Self>) {
        let Some(card) = self.card() else {
            return;
        };
        let Some(snapshot) = card.snapshot.clone() else {
            return;
        };
        // Without a chat, the main button is a new one's.
        let target = &self.handoff.target;
        let (to, refusal) = match &target.chat {
            Some((chat, _)) if !new_chat => (TestReceiver::Chat(*chat), &target.chat_refuses),
            _ => (TestReceiver::New, &target.new_refuses),
        };
        if refusal.is_some() {
            return;
        }
        let (tab, test) = (card.tab, card.test.clone());
        self.hand_over(tab, test, snapshot, to, cx);
    }

    pub(in crate::run::ui::panel) fn close_card(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focused = self.handoff.card_focus.contains_focused(window, cx);
        self.handoff.card = None;
        if focused {
            self.focus(window, cx);
        }
        cx.notify();
    }

    /// Where a failed test would go now.
    pub(crate) fn set_agent(&mut self, target: AgentTarget, cx: &mut Context<Self>) {
        if self.handoff.target != target {
            self.handoff.target = target;
            cx.notify();
        }
    }

    /// The card is open: the window keeps it up to date.
    pub(crate) fn asks_agent(&self) -> bool {
        self.card().is_some()
    }

    /// The window sent the test: from now on its chat is one click away. `returned` listens to the
    /// chat for as long as the panel says so.
    pub(crate) fn sent(
        &mut self,
        message: &TestMessage,
        chat: EntityId,
        returned: Subscription,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        telemetry::record(Metric::TestSendToAgent);
        let Some(run) = self.tabs.get(message.tab).map(|tab| tab.started_at) else {
            return;
        };
        let tabs = &self.tabs;
        self.handoff.sent.retain(|sent| {
            let tab = tabs.get(sent.tab);
            tab.is_some_and(|tab| tab.started_at == sent.run)
                && (sent.tab, &sent.test) != (message.tab, &message.test)
        });
        self.handoff.sent.push(SentTest {
            tab: message.tab,
            test: message.test.clone(),
            run,
            chat,
            _returned: returned,
        });
        self.close_card(window, cx);
    }

    /// The chat gave the test back: its text stands in the field there, and the keyboard with it.
    pub(crate) fn returned(&mut self, message: &TestMessage, cx: &mut Context<Self>) {
        self.handoff
            .sent
            .retain(|sent| (sent.tab, &sent.test) != (message.tab, &message.test));
        cx.notify();
    }

    /// The test can't go there: the card says why ([`AgentTarget`]) and what else can be done.
    pub(crate) fn refused(
        &mut self,
        message: &TestMessage,
        target: AgentTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_agent(target, cx);
        let open = self.card().is_some_and(|card| card.test == message.test);
        let in_front = self.tabs.active().is_some_and(|tab| tab.id == message.tab);
        if !open && in_front {
            // From the menu of another test: its output comes under the card.
            self.show_test(message.tab, Some(message.test.clone()), cx);
            self.bring_output(message.tab, true, cx);
            self.open_card(message.tab, message.test.clone(), cx);
            // It doesn't open for a test that runs again by now.
            if self.card().is_some() {
                window.focus(&self.handoff.card_focus);
            }
        }
        cx.notify();
    }
}

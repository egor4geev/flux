use std::time::SystemTime;

use gpui::{AppContext as _, Context, Entity, EventEmitter};

use crate::base::api::NotificationCenterEvent;
use crate::base::model::notification_center::{
    Display, Entry, NotificationCenter, NotificationGroup, card_life, display_of, groups, unread,
    unread_kind,
};
use crate::base::notifications::{
    CardEvent, Notification, NotificationKind, Notifications, Progress,
};
use crate::base::settings::{self, Settings};

pub type NotificationId = u64;

impl EventEmitter<NotificationCenterEvent> for NotificationCenter {}

impl NotificationCenter {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let cards = cx.new(|_| Notifications::new());
        cx.observe(&cards, |_, _, cx| cx.notify()).detach();
        // Closing a card or running its action: the user has seen it.
        cx.subscribe(&cards, |this, _, event, cx| match *event {
            CardEvent::Closed(id) | CardEvent::ActionRun(id) => this.mark_read(id, cx),
        })
        .detach();
        // Do Not Disturb or a group's display changed in Settings: the cards follow.
        cx.observe_global::<Settings>(|this, cx| this.settings_changed(cx))
            .detach();
        Self {
            entries: Vec::new(),
            cards,
            next_id: 0,
            do_not_disturb: settings::do_not_disturb(cx),
            journal_in_sight: false,
        }
    }

    /// The Notifications window was shown or hidden; showing it closes the cards.
    pub fn set_journal_in_sight(&mut self, in_sight: bool, cx: &mut Context<Self>) {
        self.journal_in_sight = in_sight;
        if in_sight {
            self.cards
                .update(cx, |cards, cx| cards.retain(|_| false, cx));
        }
    }

    /// The cards in the corner of the window.
    pub fn cards(&self) -> &Entity<Notifications> {
        &self.cards
    }

    /// Records `notification` in the journal and shows it as its group's display says. The id is
    /// for later changes; a notification of a hidden group is not recorded (changes to it do
    /// nothing).
    pub fn notify(&mut self, notification: Notification, cx: &mut Context<Self>) -> NotificationId {
        let id = self.next_id;
        self.next_id += 1;
        if display_of(&notification.group, cx) == Display::Hidden {
            return id;
        }
        self.entries.push(Entry {
            id,
            at: SystemTime::now(),
            notification,
            read: false,
            expired: false,
        });
        self.show_card(id, cx);
        self.changed(cx);
        id
    }

    /// Shows, updates or closes the card of entry `id` as its notification and group say now.
    fn show_card(&mut self, id: NotificationId, cx: &mut Context<Self>) {
        let Some(entry) = self.entry(id) else {
            return self.cards.update(cx, |cards, cx| cards.dismiss(id, cx));
        };
        let notification = entry.notification.clone();
        let display = display_of(&notification.group, cx);
        let life = card_life(&notification, display, settings::do_not_disturb(cx))
            .filter(|_| !entry.expired && !self.journal_in_sight);
        let source = matches!(notification.group, NotificationGroup::Plugin(_))
            .then(|| notification.group.title_in(cx));
        self.cards.update(cx, |cards, cx| match life {
            Some(life) => cards.show(id, notification, source, life, cx),
            None => cards.dismiss(id, cx),
        });
    }

    /// Changes a notification in place (a plugin's progress, a new body); a card on screen shows
    /// the change. A card that was closed doesn't come back, unless a task is done (its progress
    /// cleared): the result is news.
    pub fn update(
        &mut self,
        id: NotificationId,
        change: impl FnOnce(&mut Notification),
        cx: &mut Context<Self>,
    ) {
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) else {
            return;
        };
        let was_running = entry.notification.progress.is_some();
        change(&mut entry.notification);
        let finished = was_running && entry.notification.progress.is_none();
        if finished {
            entry.read = false;
        }
        if finished || self.cards.read(cx).is_shown(id) {
            self.show_card(id, cx);
        }
        self.changed(cx);
    }

    /// Sets or clears (`None` — the task is done) a notification's progress.
    pub fn set_progress(
        &mut self,
        id: NotificationId,
        progress: Option<Progress>,
        cx: &mut Context<Self>,
    ) {
        self.update(id, |notification| notification.progress = progress, cx);
    }

    /// The notification's actions no longer apply: its card closes, the journal shows it without
    /// them.
    pub fn expire(&mut self, id: NotificationId, cx: &mut Context<Self>) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id)
            && !entry.expired
        {
            entry.expired = true;
            self.cards.update(cx, |cards, cx| cards.dismiss(id, cx));
            self.changed(cx);
        }
    }

    /// Expires the notifications `stale` says yes to (cards offering "Continue Rebase" after the
    /// rebase is over).
    pub fn expire_where(&mut self, stale: impl Fn(&Notification) -> bool, cx: &mut Context<Self>) {
        let mut any = false;
        for entry in &mut self.entries {
            if !entry.expired && stale(&entry.notification) {
                entry.expired = true;
                any = true;
            }
        }
        self.cards
            .update(cx, |cards, cx| cards.retain(|card| !stale(card), cx));
        if any {
            self.changed(cx);
        }
    }

    /// Oldest first.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn entry(&self, id: NotificationId) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn unread_count(&self) -> usize {
        unread(&self.entries)
    }

    /// The most severe kind among the unread notifications.
    pub fn unread_kind(&self) -> Option<NotificationKind> {
        unread_kind(&self.entries)
    }

    pub fn mark_read(&mut self, id: NotificationId, cx: &mut Context<Self>) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id)
            && !entry.read
        {
            entry.read = true;
            self.changed(cx);
        }
    }

    pub fn mark_all_read(&mut self, cx: &mut Context<Self>) {
        if self.entries.iter().all(|entry| entry.read) {
            return;
        }
        for entry in &mut self.entries {
            entry.read = true;
        }
        self.changed(cx);
    }

    /// Removes a notification from the journal (and its card).
    pub fn remove(&mut self, id: NotificationId, cx: &mut Context<Self>) {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.id != id);
        self.cards.update(cx, |cards, cx| cards.dismiss(id, cx));
        if self.entries.len() != before {
            self.changed(cx);
        }
    }

    /// Empties the journal (and closes the cards).
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.entries.clear();
        self.cards.update(cx, |cards, cx| cards.clear(cx));
        self.changed(cx);
    }

    /// Settings changed: Do Not Disturb turned on closes every card; a group switched to the
    /// journal only (or hidden) loses its cards.
    fn settings_changed(&mut self, cx: &mut Context<Self>) {
        let do_not_disturb = settings::do_not_disturb(cx);
        if do_not_disturb != self.do_not_disturb {
            self.do_not_disturb = do_not_disturb;
            if do_not_disturb {
                self.cards.update(cx, |cards, cx| cards.clear(cx));
            }
        }
        let hidden: Vec<NotificationGroup> = groups(cx)
            .into_iter()
            .filter(|info| {
                matches!(
                    display_of(&info.group, cx),
                    Display::LogOnly | Display::Hidden
                )
            })
            .map(|info| info.group)
            .collect();
        if !hidden.is_empty() {
            self.cards.update(cx, |cards, cx| {
                cards.retain(|card| !hidden.contains(&card.group), cx)
            });
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(NotificationCenterEvent::Changed);
        cx.notify();
    }
}

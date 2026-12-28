use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    ClickEvent, Context, Div, EventEmitter, FontWeight, IntoElement, Render, SharedString,
    Stateful, Task, Window, div, px,
};

use crate::components::{self as ui, RADIUS_LG, RADIUS_SM};
use crate::icons::{IconName, icon};
use crate::motion::{self, Leaving};
use crate::notification_center::NotificationId;
use crate::theme::{self, Theme};
use crate::ui::notifications::{
    CardEvent, CardLife, Glide, Notification, NotificationKind, Notifications, Shown, Slot, WIDTH,
    bar, kind_icon,
};

/// How many cards are shown at most.
pub(in crate::ui::notifications) const MAX_SHOWN: usize = 4;

/// How far a card that goes slides to the right as it fades.
const EXIT_SLIDE: f32 = 2. * motion::SLIDE;

/// The icon of a card that has become a success grows from this scale, with a bounce.
const SUCCESS_SCALE: f32 = 0.5;

impl EventEmitter<CardEvent> for Notifications {}

impl Notifications {
    pub fn new() -> Self {
        Self::default()
    }

    /// Shows the card of journal entry `id`, or replaces it in place if it is shown.
    pub fn show(
        &mut self,
        id: NotificationId,
        notification: Notification,
        source: Option<SharedString>,
        life: CardLife,
        cx: &mut Context<Self>,
    ) {
        let index = self
            .slots
            .iter()
            .position(|slot| slot.shown().is_some_and(|shown| shown.id == id));
        if let Some(Slot::Shown(shown)) = index.map(|index| &mut self.slots[index]) {
            let restart = shown.life != life;
            shown.note_changes(&notification);
            shown.notification = notification;
            shown.source = source;
            if restart {
                shown.life = life;
                shown._timer = Self::timer(id, life, cx);
            }
        } else {
            // Shown again before its exit ended: it comes back in as a new card.
            self.slots.retain(|slot| slot.id() != id);
            self.slots.push(Slot::Shown(Shown {
                id,
                notification,
                source,
                life,
                _timer: Self::timer(id, life, cx),
                drawn: false,
                kind_changed: None,
                text_changed: None,
                text_at: None,
            }));
            if self.live() > MAX_SHOWN
                && let Some(oldest) = self.slots.iter().position(|slot| slot.shown().is_some())
            {
                self.leave(oldest);
            }
        }
        cx.notify();
    }

    /// How many cards are on screen (not counting the ones on their way out).
    fn live(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.shown().is_some())
            .count()
    }

    /// The card on screen at `index` goes: it slides out in its place (with animations off, it
    /// just goes).
    fn leave(&mut self, index: usize) {
        if let Slot::Shown(mut shown) = self.slots.remove(index)
            && shown.drawn
            && motion::enabled()
        {
            shown._timer = None;
            self.slots.insert(index, Slot::Leaving(Leaving::new(shown)));
        }
    }

    /// The cards on screen `go` says yes to leave; whether any did.
    fn leave_where(&mut self, go: impl Fn(&Shown) -> bool) -> bool {
        let mut any = false;
        let mut index = 0;
        while index < self.slots.len() {
            let before = self.slots.len();
            if self.slots[index].shown().is_some_and(&go) {
                self.leave(index);
                any = true;
            }
            // A card removed outright (animations off, never drawn): the next one takes its index.
            if self.slots.len() == before {
                index += 1;
            }
        }
        any
    }

    fn timer(id: NotificationId, life: CardLife, cx: &mut Context<Self>) -> Option<Task<()>> {
        let CardLife::Timed(delay) = life else {
            return None;
        };
        Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            this.update(cx, |this, cx| this.dismiss(id, cx)).ok();
        }))
    }

    /// Whether the card of entry `id` is on screen.
    pub fn is_shown(&self, id: NotificationId) -> bool {
        self.slots
            .iter()
            .any(|slot| slot.shown().is_some_and(|shown| shown.id == id))
    }

    /// Closes the card of entry `id` (the entry stays in the journal).
    pub fn dismiss(&mut self, id: NotificationId, cx: &mut Context<Self>) {
        if self.leave_where(|shown| shown.id == id) {
            cx.notify();
        }
    }

    /// Keeps only the cards `keep` says yes to (stale ones go: "Continue Rebase" after the rebase
    /// is over).
    pub fn retain(&mut self, keep: impl Fn(&Notification) -> bool, cx: &mut Context<Self>) {
        if self.leave_where(|shown| !keep(&shown.notification)) {
            cx.notify();
        }
    }

    /// Closes every card (Do Not Disturb turned on).
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        if self.leave_where(|_| true) {
            cx.notify();
        }
    }

    /// Nothing to draw: no card on screen, none on its way out.
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    fn render_card(&self, shown: &Shown, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let notification = &shown.notification;
        let id = shown.id;
        let (glyph, color) = kind_icon(notification.kind, ui);
        // Changed in place: the new icon and the new text fade in; a check of a task that has
        // succeeded grows in with a bounce.
        let fade_in = |since: Option<Instant>| {
            since.map_or(1., |since| motion::animate(since, motion::FADE, window))
        };
        let (icon_in, text_in) = (fade_in(shown.kind_changed), fade_in(shown.text_changed));
        let pop = shown
            .kind_changed
            .filter(|since| {
                notification.kind == NotificationKind::Success
                    && motion::running(*since, motion::BOUNCE)
            })
            .map(|since| motion::animate(since, motion::BOUNCE, window));
        let actions: Vec<_> = notification
            .actions
            .iter()
            .enumerate()
            .map(|(index, (label, action))| {
                let action = action.boxed_clone();
                div()
                    .id(("notification-action", id as usize * 16 + index))
                    .px_1()
                    .py_0p5()
                    .rounded(px(RADIUS_SM))
                    .cursor_pointer()
                    .text_color(ui.accent_text)
                    .hover(move |style| style.bg(ui.hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.dismiss(id, cx);
                        cx.emit(CardEvent::ActionRun(id));
                        window.dispatch_action(action.boxed_clone(), cx);
                    }))
                    .child(label.clone())
            })
            .collect();
        let group = format!("notification-{id}");
        div()
            .id(("notification", id as usize))
            .group(group.clone())
            .relative()
            .w(px(WIDTH))
            .p_3()
            .flex()
            .gap_2p5()
            .rounded(px(RADIUS_LG))
            .bg(ui.elevated)
            .border_1()
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui))
            .font_family(theme::ui_font())
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground)
            // Clicks on a card stay on it (the editor under it doesn't take focus).
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(ui::sheen(ui, RADIUS_LG))
            .child(
                div()
                    .flex_none()
                    .pt(px(1.))
                    .when(icon_in < 1., |icon| icon.opacity(icon_in))
                    .when_some(pop, |icon, value| {
                        icon.transform_scale(motion::lerp(SUCCESS_SCALE, 1., value))
                            .transform_origin(0.5, 0.5)
                    })
                    .child(icon(glyph, color).size(px(16.))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(shown.source.clone().map(|source| {
                        div()
                            .pr_5()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.dim)
                            .truncate()
                            .child(source)
                    }))
                    .child(
                        div()
                            .pr_5()
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(text_in < 1., |title| title.opacity(text_in))
                            .child(notification.title.clone()),
                    )
                    .children(notification.body.clone().map(|body| {
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .when(text_in < 1., |body| body.opacity(text_in))
                            .child(body)
                    }))
                    .children(notification.progress.map(|progress| {
                        // The card's id scopes the fraction's glide.
                        bar(progress, Some("notification-progress".into()), ui)
                    }))
                    .when(!actions.is_empty(), |column| {
                        column.child(
                            div()
                                .pt_1()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .ml(px(-4.))
                                .text_size(px(theme::TEXT_SM))
                                .children(actions),
                        )
                    }),
            )
            // Fades in under the pointer (an id keeps the fade); invisible, it still closes the
            // card.
            .child(
                div()
                    .id("notification-close-reveal")
                    .absolute()
                    .top(px(6.))
                    .right(px(6.))
                    .opacity(0.)
                    .group_hover(group, |style| style.opacity(1.))
                    .child(
                        ui::icon_button(("notification-close", id as usize), IconName::Close, ui)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.dismiss(id, cx);
                                cx.emit(CardEvent::Closed(id));
                            })),
                    ),
            )
    }
}

impl Render for Notifications {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let had_cards = !self.slots.is_empty();
        self.slots.retain(|slot| match slot {
            Slot::Shown(_) => true,
            Slot::Leaving(leaving) => !leaving.done(),
        });
        if had_cards && self.slots.is_empty() {
            // The parent checked the stack before the final exit animation finished.
            cx.notify();
        }
        for slot in &mut self.slots {
            if let Slot::Shown(shown) = slot {
                shown.drawn = true;
            }
        }
        let cards: Vec<_> = self
            .slots
            .iter()
            .map(|slot| {
                let id = slot.id() as usize;
                let card = match slot {
                    // In from the right, with a bounce — once: the card keeps its id.
                    Slot::Shown(shown) => motion::Appear::slide(motion::SLIDE, 0.)
                        .apply(("notification-in", id), self.render_card(shown, window, cx)),
                    // Out to the right, fading, taking no input.
                    Slot::Leaving(leaving) => {
                        let progress = leaving.progress(window);
                        let card = self
                            .render_card(&leaving.value, window, cx)
                            .opacity(1. - progress)
                            .transform_translate(px(EXIT_SLIDE * progress), px(0.));
                        motion::inert(card).into_any_element()
                    }
                };
                Glide::new(("notification-glide", id), card).into_any_element()
            })
            .collect();
        div().flex().flex_col().gap_2().children(cards)
    }
}

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::Message;
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Corner, MouseButton, Pixels, Point, ScrollHandle,
    SharedString, Window, anchored, deferred, div, point, px,
};

use crate::base::icons::{IconName, icon};
use crate::base::theme::{Theme, UiColors};
use crate::base::{components as ui, popup};
use crate::i18n::tr;
use crate::ui::conversation::reactions::{Reacting, reacts, shown};
use crate::ui::conversation::view::{Conversation, tool};

/// The row shows this many reactions; more — a ⌄ opens the grid.
pub(in crate::ui::conversation::reactions) const ROW: usize = 7;

/// The grid's columns and the rows in sight (the rest scroll).
const COLUMNS: usize = 8;

const GRID_ROWS: usize = 5;

/// A reaction's square, and the emoji in it.
const CELL: f32 = 36.;

const EMOJI: f32 = 20.;

/// A reaction at a bubble's foot.
const CHIP_HEIGHT: f32 = 24.;

/// The popup's inner padding.
const PADDING: f32 = 4.;

impl Conversation {
    /// Opens the row of reactions for `message` over the ☺ clicked at `at`.
    pub(in crate::ui::conversation) fn open_reactions(
        &mut self,
        message: &str,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.reacting = Some(Reacting {
            message: message.to_string(),
            at,
            expanded: false,
            scroll: ScrollHandle::new(),
        });
        cx.notify();
    }

    /// The user's reaction `emoji` on `message`, put or taken back: the plugin says which.
    fn toggle_reaction(&mut self, message: &str, emoji: &str, cx: &mut Context<Self>) {
        self.reacting = None;
        self.emit(
            UiEvent::ReactionToggled((message.to_string(), emoji.to_string())),
            cx,
        );
        cx.notify();
    }

    /// The ☺ of the hover bar, where the user may put reactions.
    pub(in crate::ui::conversation) fn render_react_button(
        &self,
        message: &Message,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.spec.reactions.is_empty() || !reacts(message) {
            return None;
        }
        let id = message.id.clone();
        Some(
            tool(SharedString::from(format!("fg-react-{id}")), ui)
                .child(icon(IconName::Smile, ui.text_muted).size(px(15.)))
                // Not over its own row: the two would take turns drawing.
                .when(self.reacting.is_none(), |button| {
                    button.tooltip(ui::tooltip(tr("Add Reaction"), None))
                })
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.open_reactions(&id, event.position(), cx)
                }))
                .into_any_element(),
        )
    }

    /// The reactions at a bubble's foot: a chip whose emoji the user may put toggles it.
    pub(in crate::ui::conversation) fn render_reaction_chips(
        &self,
        message: &Message,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let chips = message.reactions.iter().enumerate();
        chips
            .map(|(index, reaction)| {
                let toggles = reacts(message) && self.spec.reactions.contains(&reaction.emoji);
                let chosen = reaction.chosen;
                let chip = div()
                    .id(("fg-reaction", index))
                    .flex_none()
                    .h(px(CHIP_HEIGHT))
                    .my(px(3.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .rounded(px(CHIP_HEIGHT / 2.))
                    .text_size(px(12.5))
                    .bg(match chosen {
                        true => UiColors::tint(ui.accent, 0.24),
                        false => UiColors::tint(ui.foreground, 0.08),
                    })
                    .child(shown(&reaction.emoji))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(match chosen {
                                true => ui.accent_text,
                                false => ui.text_soft,
                            })
                            .child(reaction.count.to_string()),
                    );
                if !toggles {
                    return chip.into_any_element();
                }
                let (id, emoji) = (message.id.clone(), reaction.emoji.clone());
                chip.cursor_pointer()
                    .hover(move |style| match chosen {
                        true => style.bg(UiColors::tint(ui.accent, 0.35)),
                        false => style.bg(UiColors::tint(ui.foreground, 0.14)),
                    })
                    // Not a selection of the bubble's text.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.toggle_reaction(&id, &emoji, cx)
                    }))
                    .into_any_element()
            })
            .collect()
    }

    /// The open row (or grid) of reactions, over its ☺.
    pub(in crate::ui::conversation) fn render_reactions_row(
        &self,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let open = self.reacting.as_ref()?;
        let message = self.messages.get(&open.message)?;
        let all = &self.spec.reactions;
        if all.is_empty() {
            return None;
        }
        let ui = Theme::ui(cx);
        let count = if open.expanded {
            all.len()
        } else {
            all.len().min(ROW)
        };
        let cells = all[..count].iter().enumerate().map(|(index, emoji)| {
            let chosen = message
                .reactions
                .iter()
                .any(|reaction| reaction.chosen && reaction.emoji == *emoji);
            let (id, emoji) = (message.id.clone(), emoji.clone());
            div()
                .id(("fg-react-cell", index))
                .flex_none()
                .size(px(CELL))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(ui::RADIUS_SM))
                .text_size(px(EMOJI))
                .cursor_pointer()
                .when(chosen, |cell| cell.bg(UiColors::tint(ui.accent, 0.25)))
                .hover(|style| style.bg(ui.hover))
                .child(shown(&emoji))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.toggle_reaction(&id, &emoji, cx)
                }))
        });
        let more = (!open.expanded && all.len() > ROW).then(|| {
            div()
                .id("fg-react-more")
                .flex_none()
                .size(px(CELL))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(ui::RADIUS_SM))
                .cursor_pointer()
                .hover(|style| style.bg(ui.hover))
                .child(icon(IconName::ChevronDown, ui.text_muted))
                .tooltip(ui::tooltip(tr("All Reactions"), None))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(open) = this.reacting.as_mut() {
                        open.expanded = true;
                    }
                    cx.notify();
                }))
        });
        let content = if open.expanded {
            div()
                .id("fg-react-grid")
                .w(px(CELL * COLUMNS as f32))
                .max_h(px(CELL * GRID_ROWS as f32))
                .overflow_y_scroll()
                .track_scroll(&open.scroll)
                .flex()
                .flex_wrap()
                .children(cells)
        } else {
            div()
                .id("fg-react-row")
                .flex()
                .children(cells)
                .children(more)
        };
        let panel = popup::panel(ui)
            .p(px(PADDING))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.reacting = None;
                cx.notify();
            }))
            .child(content);
        // Over the ☺, from a little left of it: the row grows toward the message's side.
        let at = point(open.at.x - px(CELL / 2.), open.at.y - px(14.));
        Some(
            deferred(
                anchored()
                    .anchor(Corner::BottomLeft)
                    .position(at)
                    .snap_to_window_with_margin(px(popup::WINDOW_MARGIN))
                    .child(panel),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }
}

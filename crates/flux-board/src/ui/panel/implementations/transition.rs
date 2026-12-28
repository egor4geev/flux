//! Move only a cached page preview. The destination panel and its native slot are laid out
//! once at their final size. A reversal starts at the current interpolated rectangle.
use super::rendering::board_surface_color;
use super::thumbnail::render_preview_image;
use crate::{BoardRenderContext, BoardViewState, Deck, LogicalRect, Placement};
use flux_base::motion::{self, lerp};
use gpui::prelude::*;
use gpui::{AnyElement, Window, canvas, div, px};
use std::time::Instant;

impl BoardViewState {
    pub(in crate::ui::panel) fn observe_card(&self) -> AnyElement {
        let card = self.card_bounds.clone();
        canvas(
            move |bounds, _, _| card.set(Some(LogicalRect::from_gpui(bounds))),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }

    pub fn sync_transition(
        &mut self,
        deck: &Deck,
        recall: Option<gpui::Bounds<gpui::Pixels>>,
        window: &Window,
    ) {
        self.recall_rect = recall.map(LogicalRect::from_gpui);
        let next = if deck.is_open() || deck.has_visible_thumbnail() {
            deck.placement()
        } else {
            Placement::Hidden
        };
        if next != self.last_placement {
            let from_hidden = self.last_placement == Placement::Hidden;
            let source = self.transition_rect().or_else(|| self.destination_rect());
            self.last_placement = next;
            self.card_bounds.set(None);
            self.transition = source
                .filter(|_| motion::enabled())
                .map(|rect| (Instant::now(), rect, from_hidden));
        }
        let Some((since, _, _)) = self.transition else {
            self.progress = 1.;
            return;
        };
        let curve = if next == Placement::Hidden {
            motion::EXIT
        } else {
            motion::SMOOTH
        };
        self.progress = motion::animate(since, curve, window);
        if self.progress >= 1. {
            self.transition = None;
        }
    }

    fn destination_rect(&self) -> Option<LogicalRect> {
        if self.last_placement != Placement::Hidden {
            return self.card_bounds.get();
        }
        if let Some(button) = self.recall_rect {
            return Some(button);
        }
        let bounds = LogicalRect::from_gpui(self.chat_bounds.get()?);
        Some(LogicalRect {
            x: bounds.x + bounds.width - 30.,
            y: bounds.y + bounds.height - 30.,
            width: 18.,
            height: 18.,
        })
    }

    fn transition_rect(&self) -> Option<LogicalRect> {
        let (_, start, _) = self.transition?;
        let end = self.destination_rect().unwrap_or(start);
        let t = self.progress;
        Some(LogicalRect {
            x: lerp(start.x, end.x, t),
            y: lerp(start.y, end.y, t),
            width: lerp(start.width, end.width, t),
            height: lerp(start.height, end.height, t),
        })
    }

    pub(in crate::ui::panel) fn card_opacity(&self) -> f32 {
        ((self.progress - 0.6) / 0.4).clamp(0., 1.)
    }

    pub fn render_transition(&self, deck: &Deck, ctx: &BoardRenderContext) -> Option<AnyElement> {
        let (_, _, from_hidden) = self.transition?;
        let rect = self.transition_rect()?;
        let chat = LogicalRect::from_gpui(self.chat_bounds.get()?);
        let opacity = if self.last_placement == Placement::Hidden {
            1. - self.progress
        } else {
            let enter = if from_hidden {
                (self.progress * 3.).min(1.)
            } else {
                1.
            };
            enter * (1. - self.card_opacity())
        };
        // The thumbnail and the full page use different image fits. Let the moving
        // image disappear before revealing the text of the final layout underneath.
        let preview = render_preview_image(deck.current(), self, ctx);
        let image_opacity = if self.last_placement == Placement::Hidden {
            1.
        } else {
            ((0.60 - self.progress) / 0.18).clamp(0., 1.)
        };
        let card = div()
            .absolute()
            .left(px(rect.x - chat.x))
            .top(px(rect.y - chat.y))
            .w(px(rect.width))
            .h(px(rect.height))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(12.))
            .bg(board_surface_color(ctx.ui, ctx.dark))
            .border_1()
            .border_color(ctx.ui.island_border)
            .overflow_hidden()
            .opacity(opacity)
            .child(div().size_full().opacity(image_opacity).child(preview));
        Some(
            div()
                .absolute()
                .inset_0()
                .overflow_hidden()
                .child(card)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midway_preview_leaves_destination_geometry_intact_and_blocks_native_input() {
        let start = LogicalRect {
            x: 800.,
            y: 12.,
            width: 188.,
            height: 128.,
        };
        let end = LogicalRect {
            x: 500.,
            y: 8.,
            width: 490.,
            height: 680.,
        };
        let mut state = BoardViewState {
            last_placement: Placement::Side,
            transition: Some((Instant::now(), start, false)),
            progress: 0.5,
            ..Default::default()
        };
        state.card_bounds.set(Some(end));
        let midway = state.transition_rect().unwrap();
        assert_eq!(midway.x, 650.);
        assert_eq!(midway.height, 404.);
        assert_eq!(state.destination_rect(), Some(end));
        assert!(state.has_local_occlusion());
        state.transition = None;
        assert!(!state.has_local_occlusion());
        assert_eq!(state.transition_rect(), None);
    }
}

//! Chat and board layout for the three open placements.

use crate::composer::Composer;
use crate::transcript;
use crate::ui::chat::AgentChat;
use flux_base::icons::agent_icon_name;
use flux_base::motion::{self, TransitionExt};
use flux_base::theme::{Appearance, Theme};
use flux_board::{
    BoardCommandCallback, BoardRenderContext, Placement, WIDE_CHAT_THRESHOLD, render_ghost,
    render_menu, render_open_board, render_split_handle, render_thumbnail,
};
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, Entity, SharedString, canvas, div, px};
use std::rc::Rc;

impl AgentChat {
    /// Composes the chat conversation with the board according to `deck.placement()`.
    pub(in crate::ui::chat) fn compose_chat_with_board(
        &self,
        in_agent: bool,
        body: Div,
        strip: Option<AnyElement>,
        field: Option<Entity<Composer>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let full_board =
            !in_agent && self.session.read(cx).board_deck().placement() == Placement::Full;
        if in_agent {
            return body
                .children(strip.map(|strip| transcript::column(strip).flex_none()))
                .children(field.map(|field| {
                    transcript::column_inset(field, transcript::COLUMN_INSET - 10.).flex_none()
                }))
                .into_any_element();
        }
        let (talk, full_strip, full_field) = if full_board {
            (crate::ui::chat::frame(), strip, field)
        } else {
            let talk = body
                .children(strip.map(|strip| transcript::column(strip).flex_none()))
                .children(field.map(|field| {
                    transcript::column_inset(field, transcript::COLUMN_INSET - 10.).flex_none()
                }));
            (talk, None, None)
        };
        self.layout_with_board(talk, full_strip, full_field, cx)
    }

    fn layout_with_board(
        &self,
        talk: Div,
        strip: Option<AnyElement>,
        field: Option<Entity<Composer>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let render_ctx = self.board_render_context(cx);
        let on_cmd = self.board_command_callback(cx);
        let note_input = self.render_annotation_input(cx);
        let deck = self.session.read(cx).board_deck();
        let main_area = match deck.placement() {
            Placement::Side => {
                self.render_side_layout(talk, deck, &render_ctx, note_input, &on_cmd, cx)
            }
            Placement::Top => {
                self.render_top_layout(talk, deck, &render_ctx, note_input, &on_cmd, cx)
            }
            Placement::Full => {
                self.render_full_layout(strip, field, deck, &render_ctx, note_input, &on_cmd, cx)
            }
            Placement::Thumbnail | Placement::Hidden => talk.into_any_element(),
        };
        let ghost = render_ghost(&self.board, &render_ctx);
        let thumbnail = if deck.has_visible_thumbnail() || self.board.stretching().is_some() {
            render_thumbnail(deck, &self.board, &render_ctx, &on_cmd, cx)
        } else {
            None
        };
        let menu = render_menu(deck, &self.board, &render_ctx, &on_cmd, cx);
        div()
            .absolute()
            .inset_0()
            .child(main_area)
            .children(ghost)
            .children(thumbnail)
            .children(menu)
            .child(self.chat_bounds_observer(cx))
            .into_any_element()
    }

    fn board_render_context(&self, cx: &Context<Self>) -> BoardRenderContext {
        let theme = Theme::get(cx);
        let (chat_width, chat_height) = self.board.chat_size();
        let session = self.session.read(cx);
        let desc = session.descriptor();
        BoardRenderContext {
            scope: SharedString::from(format!("chat-{}", cx.entity_id().as_u64())),
            agent_name: SharedString::from(desc.name.clone()),
            agent_icon: agent_icon_name(&desc.icon),
            chat_width,
            chat_height,
            dark: theme.appearance == Appearance::Dark,
            ui: theme.ui,
        }
    }

    fn render_side_layout(
        &self,
        talk: Div,
        deck: &flux_board::Deck,
        ctx: &BoardRenderContext,
        note_input: Option<AnyElement>,
        on_cmd: &BoardCommandCallback,
        cx: &App,
    ) -> AnyElement {
        let dragging = self.board.dragging_split().is_some();
        let max_w = (ctx.chat_width - 180.).max(180.);
        let target_w = (ctx.chat_width * deck.side_fraction() - 9.).clamp(180., max_w);
        let panel = render_open_board(deck, &self.board, target_w, ctx, note_input, on_cmd, cx);
        let handle = render_split_handle(false, dragging, ctx, on_cmd);
        let board_wrap = if dragging {
            div()
                .flex_none()
                .w(px(target_w))
                .h_full()
                .py(px(9.))
                .pr(px(9.))
                .child(panel)
                .into_any_element()
        } else {
            div()
                .flex_none()
                .h_full()
                .py(px(9.))
                .pr(px(9.))
                .with_transition(
                    SharedString::from(format!("{}-board-side-w", ctx.scope)),
                    target_w,
                    motion::SMOOTH,
                    |wrap, w| wrap.w(px(w)),
                )
                .child(panel)
                .into_any_element()
        };
        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_row()
            .min_w_0()
            .min_h_0()
            .child(div().relative().flex_1().min_w_0().h_full().child(talk))
            .child(handle)
            .child(board_wrap)
            .into_any_element()
    }

    fn render_top_layout(
        &self,
        talk: Div,
        deck: &flux_board::Deck,
        ctx: &BoardRenderContext,
        note_input: Option<AnyElement>,
        on_cmd: &BoardCommandCallback,
        cx: &App,
    ) -> AnyElement {
        let dragging = self.board.dragging_split().is_some();
        let target_h = (ctx.chat_height * deck.top_fraction() - 9.).max(160.);
        let panel = render_open_board(
            deck,
            &self.board,
            ctx.chat_width - 18.,
            ctx,
            note_input,
            on_cmd,
            cx,
        );
        let handle = render_split_handle(true, dragging, ctx, on_cmd);
        let board_wrap = if dragging {
            div()
                .flex_none()
                .w_full()
                .h(px(target_h))
                .px(px(9.))
                .pt(px(9.))
                .child(panel)
                .into_any_element()
        } else {
            div()
                .flex_none()
                .w_full()
                .px(px(9.))
                .pt(px(9.))
                .with_transition(
                    SharedString::from(format!("{}-board-top-h", ctx.scope)),
                    target_h,
                    motion::SMOOTH,
                    |wrap, h| wrap.h(px(h)),
                )
                .child(panel)
                .into_any_element()
        };
        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .min_w_0()
            .min_h_0()
            .child(board_wrap)
            .child(handle)
            .child(div().relative().flex_1().min_h_0().w_full().child(talk))
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_full_layout(
        &self,
        strip: Option<AnyElement>,
        field: Option<Entity<Composer>>,
        deck: &flux_board::Deck,
        ctx: &BoardRenderContext,
        note_input: Option<AnyElement>,
        on_cmd: &BoardCommandCallback,
        cx: &App,
    ) -> AnyElement {
        let panel = render_open_board(
            deck,
            &self.board,
            ctx.chat_width - 18.,
            ctx,
            note_input,
            on_cmd,
            cx,
        );
        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .min_w_0()
            .min_h_0()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .px(px(9.))
                    .pt(px(9.))
                    .pb(px(6.))
                    .child(panel),
            )
            .children(strip.map(|strip| {
                div()
                    .flex_none()
                    .w_full()
                    .px(px(9.))
                    .pb(px(4.))
                    .child(strip)
            }))
            .children(field.map(|field| {
                transcript::column_inset(field, transcript::COLUMN_INSET - 10.).flex_none()
            }))
            .into_any_element()
    }

    fn chat_bounds_observer(&self, cx: &Context<Self>) -> AnyElement {
        let chat_cell = self.board.chat_bounds_cell();
        let weak = cx.weak_entity();
        canvas(
            move |bounds, _, cx| {
                let prev = chat_cell.replace(Some(bounds));
                let crossed = prev.is_some_and(|p| {
                    (f32::from(p.size.width) >= WIDE_CHAT_THRESHOLD)
                        != (f32::from(bounds.size.width) >= WIDE_CHAT_THRESHOLD)
                        || (f32::from(p.size.width) - f32::from(bounds.size.width)).abs() > 2.
                        || (f32::from(p.size.height) - f32::from(bounds.size.height)).abs() > 2.
                });
                if prev.is_none() || crossed {
                    weak.update(cx, |_, cx| cx.notify()).ok();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }

    fn board_command_callback(&self, cx: &Context<Self>) -> BoardCommandCallback {
        let weak = cx.weak_entity();
        Rc::new(move |cmd, window, cx| {
            weak.update(cx, |chat, cx| {
                chat.apply_board_command(cmd, window, cx);
            })
            .ok();
        })
    }
}

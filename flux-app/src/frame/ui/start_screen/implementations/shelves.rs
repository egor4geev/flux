//! Under the card: «Continue» with the latest chats, «Projects» with the recent ones.

use std::path::Path;

use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, Hsla, MouseButton, MouseDownEvent,
    SharedString, Stateful, Window, div, px,
};

use crate::base::agent_registry;
use crate::base::components::{self as ui, RADIUS_LG, RADIUS_MD};
use crate::base::icons::{IconName, agent_brand_color, agent_brand_icon, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::actions::PinProject;
use crate::frame::ui::start_screen::implementations::task_card::ringed;
use crate::frame::ui::start_screen::implementations::times::short_time;
use crate::frame::ui::start_screen::{
    ChatRow, ChatState, ProjectRow, Shelf, StartPage, StartPageEvent, Stop, display_name,
    shorten_path,
};
use crate::i18n::tr;

const PICTURE: f32 = 36.;
/// Longer paths are shortened in the middle.
const PATH_CHARS: usize = 60;
/// In a narrower window a row keeps its name and its time.
const ROOM_FOR_DETAILS: f32 = 620.;

impl StartPage {
    pub(super) fn render_shelves(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let tab = |id: &'static str, label: &'static str, shelf: Shelf, cx: &mut Context<Self>| {
            let on = self.shelf == shelf;
            let tab = div()
                .id(id)
                .flex_none()
                .px_2p5()
                .py_1p5()
                .rounded(px(RADIUS_MD))
                .text_size(px(14.))
                .map(|tab| match on {
                    true => tab
                        .bg(ui.hover)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui.foreground),
                    false => tab
                        .text_color(ui.text_muted)
                        .hover(|style| style.text_color(ui.foreground)),
                })
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| this.show_shelf(shelf, cx)));
            ringed(tab, on && self.is_on(Stop::Shelf, window), ui)
        };
        let chats = tab("shelf-chats", tr("Continue"), Shelf::Chats, cx);
        let projects = tab("shelf-projects", tr("Projects"), Shelf::Projects, cx);
        let open = shelf_button("start-open", IconName::FolderOpen, tr("Open Project"), ui)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(StartPageEvent::PickProject)));
        let new = shelf_button(
            "start-new",
            IconName::FolderPlus,
            tr("Start a New Project"),
            ui,
        )
        .on_click(cx.listener(|_, _, _, cx| cx.emit(StartPageEvent::NewProject)));
        let bar = div()
            .flex()
            .items_center()
            .gap_1p5()
            .pb_2p5()
            .child(chats)
            .child(projects)
            .child(div().flex_1())
            .child(ringed(open, self.is_on(Stop::OpenProject, window), ui))
            .child(ringed(new, self.is_on(Stop::NewProject, window), ui));
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(bar)
            .children(self.render_rows(window, cx))
    }

    fn render_rows(&self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let ui = Theme::ui(cx);
        if self.row_count() == 0 {
            // Not read yet: an empty list would be a wrong answer for a moment.
            if !self.loaded {
                return Vec::new();
            }
            let empty = match self.shelf {
                Shelf::Chats => ui::empty_state(
                    IconName::Chat,
                    tr("No chats yet"),
                    tr("Describe a task above: the first chat will appear here."),
                    ui,
                ),
                Shelf::Projects => ui::empty_state(
                    IconName::Folder,
                    tr("No recent projects"),
                    tr("Open a folder with code: it will be here next time."),
                    ui,
                ),
            };
            return vec![empty.py_6().into_any_element()];
        }
        let wide = f32::from(window.viewport_size().width) > ROOM_FOR_DETAILS;
        let rows: Vec<Stateful<Div>> = match self.shelf {
            Shelf::Chats => self
                .chats
                .iter()
                .enumerate()
                .map(|(index, chat)| self.chat_row(index, chat, wide, cx))
                .collect(),
            Shelf::Projects => self
                .projects
                .iter()
                .enumerate()
                .map(|(index, project)| self.project_row(index, project, wide, cx))
                .collect(),
        };
        rows.into_iter()
            .enumerate()
            .map(|(index, row)| {
                let on = self.row == index && self.is_on(Stop::List, window);
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .when(index > 0, |place| {
                        place.child(div().h(px(1.)).ml(px(55.)).mr(px(11.)).bg(ui.divider))
                    })
                    .child(ringed(row, on, ui))
                    .into_any_element()
            })
            .collect()
    }

    fn chat_row(
        &self,
        index: usize,
        chat: &ChatRow,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let descriptor = agent_registry::descriptor(&chat.agent, cx);
        let color = descriptor
            .as_ref()
            .map_or(ui.text_muted, |agent| agent_brand_color(agent, ui));
        let glyph = match &descriptor {
            Some(agent) => agent_brand_icon(agent, 21., ui),
            None => icon(IconName::Agent, color)
                .size(px(21.))
                .into_any_element(),
        };
        let agent = descriptor.map_or_else(|| chat.agent.clone(), |agent| agent.name);
        let detail = match &chat.root {
            Some(root) => format!("{}  ·  {agent}", display_name(root)),
            None => agent,
        };
        let (glyph_of, label, tone) = state_look(chat.state, ui);
        let state = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_1p5()
            .text_size(px(theme::TEXT_SM))
            .text_color(tone)
            .child(icon(glyph_of, tone).size(px(15.)))
            .when(wide, |state| state.child(label));
        row(("start-chat", index), ui)
            .child(picture(glyph, color.opacity(0.1)).rounded_full())
            .child(names(chat.title.clone(), detail, ui))
            .child(state)
            .child(time(chat.at.map(short_time), ui))
            .on_click(cx.listener(move |this, _, window, cx| this.open_row(index, window, cx)))
    }

    fn project_row(
        &self,
        index: usize,
        project: &ProjectRow,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let folder = icon(IconName::Folder, ui.accent_text)
            .size(px(20.))
            .into_any_element();
        let when = if project.missing {
            Some(tr("Folder not found").to_string())
        } else {
            project.opened.map(short_time)
        };
        let branch = project.branch.clone().filter(|_| wide).map(|branch| {
            div()
                .flex_none()
                .max_w(px(180.))
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(branch)
        });
        let name = SharedString::from(display_name(&project.root));
        row(("start-project", index), ui)
            .group("start-project")
            .child(
                picture(folder, ui.accent_soft)
                    .rounded(px(RADIUS_LG))
                    .when(project.missing, |picture| picture.opacity(0.5)),
            )
            .child(
                names(name, path_label(&project.root), ui)
                    .when(project.missing, |names| names.opacity(0.6)),
            )
            .children(branch)
            .child(match project.missing {
                true => time(when, ui).w_auto().text_color(ui.warning),
                false => time(when, ui),
            })
            .child(star(index, project, ui))
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_row(index, window, cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_project_menu(index, event.position, window, cx);
                }),
            )
    }
}

fn path_label(path: &Path) -> String {
    shorten_path(&tilde(path), PATH_CHARS)
}

/// The star of a project: a pinned one keeps it, another shows it under the pointer.
fn star(index: usize, project: &ProjectRow, ui: UiColors) -> Stateful<Div> {
    let (glyph, color, hint) = if project.pinned {
        (IconName::StarFilled, ui.warning, tr("Unpin"))
    } else {
        (IconName::Star, ui.text_muted, tr("Pin"))
    };
    let pin = PinProject {
        root: project.root.clone(),
        pinned: !project.pinned,
    };
    div()
        .id(("start-star", index))
        .flex_none()
        .p_1()
        .rounded(px(ui::RADIUS_SM))
        .hover(|style| style.bg(ui.pressed))
        .when(!project.pinned, |star| {
            star.opacity(0.)
                .group_hover("start-project", |style| style.opacity(1.))
        })
        .child(icon(glyph, color).size(px(15.)))
        .tooltip(ui::tooltip(hint, None))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            window.dispatch_action(Box::new(pin.clone()), cx);
        })
}

fn state_look(state: ChatState, ui: UiColors) -> (IconName, &'static str, Hsla) {
    match state {
        ChatState::Waiting => (IconName::Warning, tr("Waiting for you"), ui.warning),
        ChatState::Working => (IconName::Clock, tr("Working"), ui.accent_text),
        ChatState::Done => (IconName::CheckCircle, tr("Done"), ui.success),
        ChatState::Failed => (IconName::Error, tr("Failed"), ui.error),
        ChatState::Saved => (IconName::Chat, tr("Chat"), ui.text_muted),
    }
}

fn row(id: (&'static str, usize), ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .flex()
        .items_center()
        .gap_3()
        .px(px(11.))
        .py(px(12.))
        .rounded(px(RADIUS_LG))
        .hover(|style| style.bg(ui.hover))
        .active(|style| style.bg(ui.pressed))
}

fn picture(glyph: AnyElement, background: Hsla) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(PICTURE))
        .bg(background)
        .child(glyph)
}

fn names(title: SharedString, detail: String, ui: UiColors) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_0p5()
        .child(
            div()
                .truncate()
                .text_size(px(14.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.foreground)
                .child(title),
        )
        .child(
            div()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(detail),
        )
}

fn time(label: Option<String>, ui: UiColors) -> Div {
    div()
        .flex_none()
        .w(px(64.))
        .flex()
        .justify_end()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .children(label)
}

/// A button at the right end of the lists' bar.
fn shelf_button(
    id: &'static str,
    name: IconName,
    label: &'static str,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .min_w_0()
        .flex()
        .items_center()
        .gap_1p5()
        .px_2p5()
        .py_1p5()
        .rounded(px(RADIUS_MD))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ui.accent_text)
        .hover(move |style| style.bg(ui.accent_soft))
        .active(move |style| style.bg(ui.pressed))
        .child(icon(name, ui.accent_text).flex_none().size(px(16.)))
        .child(div().min_w_0().truncate().child(label))
}

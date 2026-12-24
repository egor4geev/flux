//! The left column: the name with the package's identifier, the folder, the preset, the first task.

use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{Context, Div, Focusable, FontWeight, SharedString, Stateful, Window, canvas, div, px};

use crate::base::agent_registry;
use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::start_screen::shorten_path;
use crate::i18n::{tr, trf};
use crate::project::services::new_project::Destination;
use crate::project::ui::new_project::implementations::messages;
use crate::project::ui::new_project::implementations::parts::{badge, field, framed, line};
use crate::project::ui::new_project::{NewProjectForm, Stop};

/// About how wide a character of the folder's path is.
const PATH_CHARACTER: f32 = 7.2;
/// What stands beside the path in its field: the icon, "Browse…", the gaps.
const PATH_AROUND: f32 = 140.;
/// The task's field: three lines at least.
const TASK_HEIGHT: f32 = 74.;

impl NewProjectForm {
    /// The fields, in a column `width` wide.
    pub(in crate::project::ui::new_project) fn render_fields(
        &self,
        width: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_name(window, cx))
            .child(self.render_location(width, window, cx))
            .child(self.render_preset(window, cx))
            .child(self.render_task(window, cx))
    }

    fn render_name(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let name = self.project_name(cx);
        let error = match self.name_error(cx) {
            Some(error) => Some(messages::about_name(error)),
            None => self
                .destination
                .and_then(|found| messages::about_taken(found, &self.parent, &name)),
        };
        let focused = self.name.focus_handle(cx).is_focused(window);
        let input = div()
            .id("new-project-name")
            .w_full()
            .px(px(11.))
            .on_click(cx.listener(|this, _, window, cx| this.go_to(Stop::Name, window, cx)))
            .child(self.name.clone());
        field(tr("Project Name"), None, ui)
            .child(framed("new-project-name-ring", focused, ui, input))
            .children(line(error.map(Into::into), None, ui))
            .when(self.shows_identifier(cx), |field| {
                field.child(self.render_identifier(&name, window, cx))
            })
    }

    /// "Package identifier: `moy-proekt` Edit", or its field.
    fn render_identifier(&self, name: &str, window: &Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let Some((kind, id)) = self.identifier(name) else {
            return div();
        };
        let error = (!kind.accepts(&id)).then(|| messages::about_identifier(kind).into());
        let hint =
            (!name.is_empty()).then(|| trf("The folder’s name stays “{0}”.", &[&name]).into());
        let link = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .flex_none()
                .px_1()
                .rounded(px(4.))
                .cursor_pointer()
                .text_color(ui.accent_text)
                .hover(move |style| style.bg(ui.accent_soft))
                .child(label)
        };
        let row = div()
            .w_full()
            .flex()
            .items_center()
            .gap_1p5()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .child(div().flex_none().child(tr("Package identifier:")));
        let row = if self.editing_identifier {
            row.child(div().flex_1().min_w_0().child(self.identifier.clone()))
                .child(link("new-project-id-done", tr("Done")).on_click(
                    cx.listener(|this, _, window, cx| this.finish_identifier(window, cx)),
                ))
        } else {
            row.child(
                div()
                    .min_w_0()
                    .truncate()
                    .px(px(5.))
                    .rounded(px(4.))
                    .bg(ui.hover)
                    .font_family(theme::code_font())
                    .text_color(ui.foreground)
                    .child(id),
            )
            .child(
                ringed(
                    link("new-project-id-edit", tr("Change")),
                    self.is_on(Stop::Identifier, window),
                    ui,
                )
                .on_click(cx.listener(|this, _, window, cx| this.edit_identifier(window, cx))),
            )
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(row)
            .children(line(error, hint, ui))
    }

    fn render_location(&self, width: f32, window: &Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let error = self
            .destination
            .and_then(|found| messages::about_parent(found, &self.parent));
        let hint = match self.destination {
            Some(Destination::Empty) => {
                tr("There is an empty folder with this name: the project will be in it.")
            }
            _ => tr("The project will be in a new subfolder."),
        };
        let path = tilde(&self.parent);
        let room = ((width - PATH_AROUND) / PATH_CHARACTER).max(12.) as usize;
        let choice = choice("new-project-location", ui)
            .child(icon(IconName::FolderOpen, ui.accent_text).size(px(16.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(shorten_path(&path, room)),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.accent_text)
                    .child(tr("Browse…")),
            )
            .when(self.picking, |choice| choice.opacity(0.6))
            .tooltip(ui::tooltip(path, None))
            .on_click(cx.listener(|this, _, window, cx| this.pick_parent(window, cx)));
        let on = self.is_on(Stop::Location, window);
        field(tr("Location"), None, ui)
            .child(framed("new-project-location-ring", on, ui, choice))
            .children(line(error.map(Into::into), Some(hint.into()), ui))
    }

    fn render_preset(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let preset = self.preset();
        let bounds = self.preset_bounds.clone();
        let choice = choice("new-project-preset-field", ui)
            .child(badge(preset, ui))
            .child(div().flex_1().min_w_0().truncate().child(tr(&preset.title)))
            .child(
                icon(IconName::ChevronDown, ui.text_muted)
                    .flex_none()
                    .size(px(14.)),
            )
            .on_click(cx.listener(|this, _, window, cx| match this.menu {
                Some(_) => this.close_menu(cx),
                None => this.open_menu(window, cx),
            }));
        let on = self.menu.is_some() || self.is_on(Stop::Preset, window);
        field(tr("Preset"), None, ui).child(
            div()
                .relative()
                .child(
                    canvas(move |drawn, _, _| bounds.set(drawn), |_, _, _, _| ())
                        .absolute()
                        .size_full(),
                )
                .child(framed("new-project-preset-ring", on, ui, choice)),
        )
    }

    /// The task, with the agent it goes to in its label.
    fn render_task(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let empty = self.task.read(cx).text().trim().is_empty();
        let agent = self
            .task_agent(cx)
            .map(|id| agent_registry::display_name(&id, cx));
        let hint = match &agent {
            Some(agent) => (!empty).then(|| {
                trf(
                    "{0} will get the task in a new chat as soon as the project opens.",
                    &[agent],
                )
            }),
            None => Some(
                tr("No agent is ready to take a task. Connect one in Settings → Agents.").into(),
            ),
        };
        let label: SharedString = match &agent {
            Some(agent) => trf("First task for {0}", &[agent]).into(),
            None => tr("First task").into(),
        };
        let focused = self.task.focus_handle(cx).is_focused(window);
        let input = div()
            .id("new-project-task")
            .w_full()
            .min_h(px(TASK_HEIGHT))
            .px(px(11.))
            .py(px(10.))
            .cursor_text()
            .on_click(cx.listener(|this, _, window, cx| this.go_to(Stop::Task, window, cx)))
            .child(self.task.clone());
        field(label, Some(tr("optional").into()), ui)
            .child(framed("new-project-task-ring", focused, ui, input))
            .children(line(self.task_error.clone(), hint.map(Into::into), ui))
    }
}

/// The inside of a field that is pressed, not typed in.
fn choice(id: &'static str, ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .min_h(px(38.))
        .px(px(11.))
        .flex()
        .items_center()
        .gap_2()
        // The frame's corners, inside its border.
        .rounded(px(RADIUS_SM - 1.))
        .text_size(px(13.))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .active(move |style| style.bg(ui.pressed))
}

/// The ring of the keyboard around a small element.
pub(in crate::project::ui::new_project) fn ringed(
    element: Stateful<Div>,
    on: bool,
    ui: UiColors,
) -> Stateful<Div> {
    element.when(on, |element| {
        element.shadow(ui::focus_ring_at(ui, 1., false))
    })
}

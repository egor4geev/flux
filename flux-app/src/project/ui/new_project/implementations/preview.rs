//! The right column: what the preset is, where the project will be, its files, what to do after.

use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, div, px};

use crate::base::icons::{IconName, file_icon, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::project::model::new_project::{check_name, plan};
use crate::project::ui::new_project::NewProjectForm;

/// About nine rows of files; the rest scroll.
const FILES_HEIGHT: f32 = 207.;

impl NewProjectForm {
    pub(in crate::project::ui::new_project) fn render_preview(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let preset = self.preset();
        let name = self.project_name(cx);
        let folder = match check_name(&name) {
            Ok(()) => name.as_str(),
            Err(_) => tr("new project"),
        };
        let separator = std::path::MAIN_SEPARATOR;
        let target = format!("{}{separator}", tilde(&self.parent.join(folder)));
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr(&preset.title)),
            )
            .child(
                div()
                    .mt(px(7.))
                    .mb(px(13.))
                    .text_size(px(12.5))
                    .line_height(px(19.))
                    .text_color(ui.text_muted)
                    .child(tr(&preset.description)),
            )
            .child(
                // Whole, on as many lines as it takes: this is where the files go.
                div()
                    .w_full()
                    .pb(px(10.))
                    .border_b_1()
                    .border_color(ui.divider)
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_SM))
                    .line_height(px(18.))
                    .text_color(ui.text_soft)
                    .child(target),
            )
            .child(self.render_files(&name, ui))
            .children(self.render_steps(ui))
    }

    /// The very list that will be written.
    fn render_files(&self, name: &str, ui: UiColors) -> impl IntoElement + use<> {
        let identifier = self.identifier(name).map(|(_, id)| id);
        let files = plan(self.preset(), name, &identifier.unwrap_or_default()).unwrap_or_default();
        let row = || {
            div()
                .w_full()
                .h(px(23.))
                .flex()
                .items_center()
                .gap_1p5()
                .text_size(px(theme::TEXT_SM))
        };
        div()
            .id("new-project-files")
            .my(px(11.))
            .max_h(px(FILES_HEIGHT))
            .overflow_y_scroll()
            .when(files.is_empty(), |list| {
                list.child(
                    row()
                        .text_color(ui.text_muted)
                        .child(icon(IconName::Folder, ui.text_muted).size(px(14.)))
                        .child(tr("The folder will be empty")),
                )
            })
            .children(files.into_iter().map(|file| {
                let name = file.path.rsplit('/').next().unwrap_or(&file.path);
                row()
                    .child(file_icon(name, &ui).render().size(px(14.)))
                    .child(div().flex_1().min_w_0().truncate().child(file.path.clone()))
            }))
    }

    /// "After it is created": the commands, for the user to run.
    fn render_steps(&self, ui: UiColors) -> Option<Div> {
        let preset = self.preset();
        let steps = div()
            .pt(px(10.))
            .border_t_1()
            .border_color(ui.divider)
            .flex()
            .flex_col()
            .gap(px(6.))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .child(tr("After it is created"));
        if let Some(hint) = &preset.hint {
            return Some(steps.child(div().text_color(ui.text_soft).child(tr(hint))));
        }
        (!preset.steps().is_empty()).then(|| {
            steps.child(
                div()
                    .font_family(theme::code_font())
                    .text_size(px(11.5))
                    .line_height(px(18.))
                    .text_color(ui.text_soft)
                    .children(preset.steps().iter().map(|step| div().child(step.clone()))),
            )
        })
    }
}

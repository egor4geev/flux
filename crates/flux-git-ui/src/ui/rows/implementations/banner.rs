use gpui::prelude::*;
use gpui::{Action, AnyElement, Div, FontWeight, div, px, relative};

use crate as git;
use crate::model::operation::{Banner, BannerAction};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::UiColors;

/// The operation in progress in the repository `repo`: what it is, "2 of 5" with a bar, what is next, and its buttons
/// (they send the repository's own actions). The caller gives it its margins.
pub(crate) fn banner(repo: usize, banner: &Banner, ui: UiColors) -> Div {
    let color = if banner.conflicts {
        ui.warning
    } else {
        ui.accent
    };
    let glyph = match banner.conflicts {
        true => IconName::Warning,
        false => IconName::Branch,
    };
    let head = div()
        .flex()
        .items_center()
        .gap(px(7.))
        .child(icon(glyph, color).size(px(15.)).flex_none())
        .child(
            div()
                .id(("operation-title", repo))
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .tooltip(ui::tooltip(banner.title.clone(), None))
                .child(banner.title.clone()),
        )
        .children(banner.step.map(|(step, total)| {
            div()
                .flex_none()
                .text_size(px(11.5))
                .text_color(ui.text_muted)
                .child(trf("{0} of {1}", &[&step, &total]))
        }));
    let buttons = banner
        .actions
        .iter()
        .enumerate()
        .map(|(at, action)| button(repo, *action, at == 0, ui));
    div()
        .px(px(11.))
        .pt(px(9.))
        .pb(px(10.))
        .flex()
        .flex_col()
        .rounded(px(ui::RADIUS_MD))
        .bg(UiColors::tint(color, 0.1))
        .border_1()
        .border_color(UiColors::tint(color, 0.28))
        .text_size(px(12.5))
        .text_color(ui.foreground)
        .child(head)
        .children(banner.share().map(|share| progress(share, ui)))
        .child(
            div()
                .pt_1()
                .pb_2()
                .text_size(px(12.))
                .line_height(px(17.))
                .text_color(ui.text_soft)
                .child(banner.text.clone()),
        )
        .child(div().flex().flex_wrap().gap(px(6.)).children(buttons))
}

fn progress(share: f32, ui: UiColors) -> Div {
    div()
        .mt(px(7.))
        .mb(px(2.))
        .w_full()
        .h(px(3.))
        .rounded(px(1.5))
        .bg(ui.pressed)
        .child(
            div()
                .h_full()
                .w(relative(share.clamp(0., 1.)))
                .rounded(px(1.5))
                .bg(ui.accent),
        )
}

fn button(repo: usize, action: BannerAction, first: bool, ui: UiColors) -> AnyElement {
    let (label, send): (&'static str, Box<dyn Action>) = match action {
        BannerAction::Resolve => (tr("Resolve…"), Box::new(git::ResolveConflicts)),
        BannerAction::Continue => (
            tr("Continue"),
            Box::new(git::ContinueRepoOperation { repo }),
        ),
        BannerAction::Skip => (tr("Skip"), Box::new(git::SkipRepoCommit { repo })),
        BannerAction::Abort => (tr("Abort"), Box::new(git::AbortRepoOperation { repo })),
    };
    let id = ("operation-button", repo * 4 + action as usize);
    let button = match first && action != BannerAction::Abort {
        true => ui::primary_button(id, label, true, ui),
        false => ui::text_button(id, label, false, ui),
    };
    button
        .h(px(25.))
        .px(px(9.))
        .text_size(px(12.))
        .on_click(move |_, window, cx| window.dispatch_action(send.boxed_clone(), cx))
        .into_any_element()
}

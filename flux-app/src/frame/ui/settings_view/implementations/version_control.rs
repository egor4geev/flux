//! Settings → Version Control: Update Project's method.

use gpui::prelude::*;
use gpui::{AnyElement, App};

use crate::base::icons::IconName;
use crate::base::params::{Choice, Control, Param, ParamList, note};
use crate::base::settings::{self, UpdatePreference};
use crate::base::theme::Theme;
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::{tr, trf};

pub(super) fn page() -> Page {
    let body = Body::Drawn(|_, _, _, cx| render(cx));
    let icon = PageIcon::Named(IconName::Branch);
    Page::new(
        Section::VersionControl,
        Group::Coding,
        tr("Version Control"),
        icon,
        body,
    )
    .lead("")
    .params(|_, _, cx| params(cx))
}

fn params(cx: &App) -> Vec<Param> {
    let methods = vec![
        Choice::new(UpdatePreference::Merge.key(), tr("Merge"))
            .detail(tr("Incoming commits are merged into the current branch")),
        Choice::new(UpdatePreference::Rebase.key(), tr("Rebase")).detail(tr(
            "Your local commits are replayed on top of the incoming ones",
        )),
        Choice::new(UpdatePreference::Ask.key(), tr("Ask every time"))
            .detail(tr("Update Project asks before it starts")),
    ];
    vec![
        Param::new(
            "git.update_method",
            tr("How to bring incoming commits"),
            Control::Radio(methods),
            settings::update_method(cx).key(),
            UpdatePreference::default().key(),
            |value, _, cx| {
                if let Some(method) = value.as_str().and_then(UpdatePreference::from_key) {
                    settings::set_update_method(method, cx);
                }
            },
        )
        .heading(tr("Update Project"))
        .hint(tr(
            "Local changes are stashed for the update and come back after it.",
        ))
        .words("git pull merge rebase stash branch ветка"),
    ]
}

fn render(cx: &App) -> AnyElement {
    let ui = Theme::ui(cx);
    let keys = crate::base::keymap::shortcut("git::UpdateProject", "cmd-t");
    ParamList::new(params(cx))
        .under(
            tr("Update Project"),
            note(trf("The Update Project command: {0}.", &[&keys]), ui),
        )
        .into_any_element()
}

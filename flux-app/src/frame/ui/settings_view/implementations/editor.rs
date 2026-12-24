//! Settings → Editor: soft wraps, Markdown, the terminal ([`EditorSettingsPage`]).

use gpui::prelude::*;

use crate::base::icons::IconName;
use crate::editor::settings::{EditorSettingsPage, params};
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::Drawn(|_, _, _, _| EditorSettingsPage.into_any_element());
    let icon = PageIcon::Named(IconName::Pencil);
    Page::new(Section::Editor, Group::Coding, tr("Editor"), icon, body)
        .lead("")
        .params(|_, _, cx| params(cx))
}

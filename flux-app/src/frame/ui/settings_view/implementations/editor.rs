//! Settings → Editor: soft wraps ([`EditorSettingsPage`]).

use gpui::prelude::*;

use crate::base::icons::IconName;
use crate::editor::settings::EditorSettingsPage;
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::View {
        make: |_, _, window, cx| cx.new(|cx| EditorSettingsPage::new(window, cx)).into(),
        shown: |_, _, _| {},
    };
    let icon = PageIcon::Named(IconName::Pencil);
    Page::new(Section::Editor, Group::Coding, tr("Editor"), icon, body)
}

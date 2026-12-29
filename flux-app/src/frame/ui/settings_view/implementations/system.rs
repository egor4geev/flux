//! Settings → System: how projects open, the language, What's New.

use gpui::prelude::*;
use gpui::{AnyElement, App};

use crate::base::components::{self as ui, NoticeKind};
use crate::base::icons::IconName;
use crate::base::params::{Choice, Control, Param, ParamList};
use crate::base::settings::{
    self, LanguageChoice, OpenProjectIn, ProjectSettings, WelcomeSettings,
};
use crate::base::theme::Theme;
use crate::frame::appearance_settings::set_language;
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::{self, Lang, tr, trf};

pub(super) fn page() -> Page {
    let body = Body::Drawn(|_, _, _, cx| render(cx));
    let icon = PageIcon::Named(IconName::Settings);
    Page::new(
        Section::System,
        Group::Basics,
        tr("System Settings"),
        icon,
        body,
    )
    .lead("")
    .params(|_, _, cx| params(cx))
}

fn params(cx: &App) -> Vec<Param> {
    let mut params = projects(cx);
    params.push(language_param(cx));
    params.push(
        Param::switch(
            "welcome.whats_new",
            tr("Show “What’s New”"),
            settings::welcome(cx).whats_new,
            WelcomeSettings::default().whats_new,
            |on, _, cx| settings::update_welcome(cx, |welcome| welcome.whats_new = on),
        )
        .heading(tr("After an update"))
        .hint(tr("Once, after a new version is installed."))
        .words(tr("news release version")),
    );
    params.push(Param::switch("privacy.share_usage", tr("Share data with Flux"), settings::share_usage(cx), false,
        |on, _, cx| settings::set_share_usage(on, cx))
        .heading(tr("Usage statistics"))
        .hint(tr("Local testing only. Counts feature use and errors without code, messages or file paths.")));
    params
}

fn projects(cx: &App) -> Vec<Param> {
    let projects = settings::projects(cx);
    let default = ProjectSettings::default();
    let places = vec![
        Choice::new(OpenProjectIn::NewWindow.key(), tr("New window")).detail(tr(
            "The project gets a window of its own; the open one stays as it is",
        )),
        Choice::new(OpenProjectIn::ThisWindow.key(), tr("This window")).detail(tr(
            "The open project closes, keeping its tabs for next time, and the new one takes its place",
        )),
        Choice::new(OpenProjectIn::Ask.key(), tr("Ask")).detail(tr(
            "Flux asks every time; “Don’t ask again” remembers the answer here",
        )),
    ];
    vec![
        Param::switch(
            "projects.reopen",
            tr("Reopen projects on startup"),
            projects.reopen,
            default.reopen,
            |on, _, cx| settings::update_projects(cx, |projects| projects.reopen = on),
        )
        .heading(tr("Projects"))
        .hint(tr(
            "Flux started from the Dock or the Finder opens the projects that were open when it quit.",
        ))
        .words(tr("startup restore session")),
        Param::new(
            "projects.open_in",
            tr("Open project in"),
            Control::Radio(places),
            projects.open_in.key(),
            default.open_in.key(),
            |value, _, cx| {
                if let Some(place) = value.as_str().and_then(OpenProjectIn::from_key) {
                    settings::update_projects(cx, |projects| projects.open_in = place);
                }
            },
        )
        .heading(tr("Projects"))
        .hint(tr("When the window already has another project."))
        .words(tr("window")),
    ]
}

/// The language of the interface, here and in the first run.
pub(crate) fn language_param(cx: &App) -> Param {
    let system = i18n::lang_name(i18n::system_lang());
    let languages = vec![
        Choice::new(LanguageChoice::System.key(), tr("System")).detail(trf("Now: {0}", &[&system])),
        Choice::new(LanguageChoice::English.key(), i18n::lang_name(Lang::En)),
        Choice::new(LanguageChoice::Russian.key(), i18n::lang_name(Lang::Ru)),
    ];
    Param::new(
        "appearance.language",
        tr("Interface language"),
        Control::Radio(languages),
        settings::appearance(cx).language.key(),
        LanguageChoice::default().key(),
        |value, _, cx| {
            if let Some(choice) = value.as_str().and_then(LanguageChoice::from_key) {
                set_language(choice, cx);
            }
        },
    )
    .heading(tr("Language"))
    .hint(tr(
        "Menus, windows and messages. Notifications already shown stay as they were.",
    ))
    // Whoever doesn't read the language of the interface looks for it in their own.
    .words("language english russian язык русский английский перевод")
}

fn render(cx: &App) -> AnyElement {
    let ui = Theme::ui(cx);
    // `FLUX_LANG` wins over the choice made here.
    let pinned = i18n::override_lang().map(|(value, _)| {
        ui::notice(
            NoticeKind::Warning,
            trf(
                "FLUX_LANG={0} sets the language of this run; the choice applies without it.",
                &[&value],
            ),
            ui,
        )
    });
    let list = ParamList::new(params(cx));
    match pinned {
        Some(notice) => list.under(tr("Language"), notice),
        None => list,
    }
    .into_any_element()
}

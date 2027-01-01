//! Settings → Boards: which sites agents' boards open without a question.

use flux_board::SharedSites;
use gpui::prelude::*;
use gpui::{AnyElement, App, SharedString};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::params::{Line, Param, ParamList, Section as Part, card, column, note};
use crate::base::settings;
use crate::base::theme::{Theme, UiColors};
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::Drawn(|_, _, _, cx| render(cx));
    let icon = PageIcon::Named(IconName::Gallery);
    Page::new(Section::Boards, Group::Agents, tr("Boards"), icon, body)
        .lead(tr(
            "A board goes online only with your permission, site by site.",
        ))
        .params(|_, _, cx| params(cx))
}

fn params(cx: &App) -> Vec<Param> {
    vec![
        Param::switch(
            "boards.shared_sites",
            tr("One list of sites for every board"),
            settings::shared_board_sites(cx),
            false,
            |on, _, cx| settings::set_shared_board_sites(on, cx),
        )
        .hint(tr(
            "A site you always allow on one board opens on the others too.",
        ))
        .words("network internet permission allow сеть интернет разрешения доступ"),
    ]
}

fn render(cx: &App) -> AnyElement {
    let ui = Theme::ui(cx);
    let globe = note(
        tr("The globe on a board shows what that board may open."),
        ui,
    );
    let sites = settings::shared_board_sites(cx).then(|| {
        Part::new(tr("Allowed for every board")).child(card(rows(SharedSites::all(cx), ui), ui))
    });
    column()
        .child(ParamList::new(params(cx)).under("", globe))
        .children(sites)
        .into_any_element()
}

fn rows(sites: &[String], ui: UiColors) -> Vec<Line> {
    if sites.is_empty() {
        let hint = tr("A site appears here when you choose “Always” in a board’s question.");
        return vec![Line::new(tr("No sites yet")).hint(hint)];
    }
    let row = |site: &String| {
        let revoked = site.clone();
        let id = SharedString::from(format!("boards-revoke-{site}"));
        let revoke = ui::text_button(id, tr("Revoke"), true, ui)
            .on_click(move |_, _, cx| SharedSites::revoke(&revoked, cx));
        Line::new(site.clone()).control(revoke).level()
    };
    sites.iter().map(row).collect()
}

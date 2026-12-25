use flux_plugin::catalog::Category;
use gpui::{App, SharedString};

use crate::base::params::{Extra, Param};
use crate::base::settings;
use crate::i18n::tr;
use crate::model::manager::{Place, Shown, translated};

/// The parameter of the Plugins page: whether Flux looks for new versions when it starts.
pub(crate) const CHECK_UPDATES: &str = "plugins.check_updates";

/// The places of the page's menu: Install Plugin from Disk…, Check for Updates.
pub(crate) const MENU: &str = "plugins.menu";

/// Where a link leads: `catalog` and `catalog:<category>` (`languages`, `themes`, `icons`, `tools`), a
/// place of the page, or a plugin's id — an installed one or one of the catalog.
pub(crate) fn place_of(target: &str, installed: bool) -> Place {
    match target {
        "catalog" => return Place::Category(None),
        "catalog:languages" => return Place::Category(Some(Category::Languages)),
        "catalog:themes" => return Place::Category(Some(Category::Themes)),
        "catalog:icons" => return Place::Category(Some(Category::Icons)),
        "catalog:tools" => return Place::Category(Some(Category::Tools)),
        CHECK_UPDATES | MENU => return Place::List,
        _ => {}
    }
    let id = SharedString::from(target.to_string());
    if installed {
        Place::Installed(id)
    } else {
        Place::Offered(id)
    }
}

/// The parameters of the Plugins page.
pub fn manager_params(cx: &App) -> Vec<Param> {
    vec![
        Param::switch(
            CHECK_UPDATES,
            tr("Plugin updates at start"),
            settings::check_plugin_updates(cx),
            true,
            |on, _, cx| settings::set_check_plugin_updates(on, cx),
        )
        .hint(tr(
            "Flux looks for new versions in the catalog when it starts.",
        ))
        .words(tr("check for updates automatically")),
    ]
}

/// What else the search finds on the page: its menu and the installed plugins.
pub(crate) fn extras(plugins: Vec<Shown>) -> Vec<Extra> {
    let menu = [
        Extra::new(MENU, tr("Install Plugin from Disk…"))
            .hint(tr("A folder or an archive"))
            .words(tr("install file developer")),
        Extra::new("catalog", tr("Plugin catalog"))
            .hint(tr("Languages, themes, icons and tools"))
            .words(tr("install marketplace store")),
    ];
    let plugins = plugins.into_iter().map(|plugin| {
        let state = if plugin.on() {
            tr("Installed plugin")
        } else {
            tr("Disabled")
        };
        let description = translated(&plugin.entry, &plugin.manifest().description).to_string();
        Extra::new(plugin.id.clone(), plugin.name())
            .hint(format!("{state} · {description}"))
            .words(tr("plugin extension"))
    });
    menu.into_iter().chain(plugins).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_leads_to_a_category_a_plugin_or_the_list() {
        assert_eq!(place_of("catalog", false), Place::Category(None));
        assert_eq!(
            place_of("catalog:themes", false),
            Place::Category(Some(Category::Themes))
        );
        assert_eq!(
            place_of("catalog:icons", false),
            Place::Category(Some(Category::Icons))
        );
        assert_eq!(place_of(CHECK_UPDATES, false), Place::List);
        assert_eq!(
            place_of("flux.todo", true),
            Place::Installed("flux.todo".into())
        );
        assert_eq!(
            place_of("flux.solarized", false),
            Place::Offered("flux.solarized".into())
        );
    }
}

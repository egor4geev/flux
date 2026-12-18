use flux_plugin::api::ui::PanelTab;

use crate::i18n::tr;

/// A tab's place in the per-tab arrays.
pub(in crate::plugins::ui::conversation::panel) fn slot(tab: PanelTab) -> usize {
    match tab {
        PanelTab::Emoji => 0,
        PanelTab::Stickers => 1,
        PanelTab::Gifs => 2,
    }
}

pub(in crate::plugins::ui::conversation::panel) fn tab_title(tab: PanelTab) -> &'static str {
    match tab {
        PanelTab::Emoji => tr("Emoji"),
        PanelTab::Stickers => tr("Stickers"),
        PanelTab::Gifs => tr("GIF"),
    }
}

pub(in crate::plugins::ui::conversation::panel) fn search_placeholder(
    tab: PanelTab,
) -> &'static str {
    match tab {
        PanelTab::Emoji => tr("Search Emoji"),
        PanelTab::Stickers => tr("Search Stickers"),
        PanelTab::Gifs => tr("Search GIFs"),
    }
}

use gpui::prelude::*;
use gpui::{App, IntoElement, Window};

use crate::ui::settings_page::{EditorSettingsPage, MASKS, params, wrap_example};
use crate::wrap::ToggleSoftWrap;
use flux_base::i18n::{tr, trf};
use flux_base::params::{ParamList, note};
use flux_base::theme::Theme;
use flux_base::{components as ui, settings};

impl RenderOnce for EditorSettingsPage {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let wraps = tr("Soft Wraps");
        // ⌃⌥W, as the command has it.
        let keys = ui::shortcut_for(&ToggleSoftWrap, cx).map(|keys| {
            note(
                trf(
                    "{0} turns the wrap on or off in the current file. A commit message always wraps.",
                    &[&keys],
                ),
                ui,
            )
        });
        let list = ParamList::new(params(cx))
            .wide(MASKS)
            .under(wraps, wrap_example(&settings::editor(cx), ui));
        match keys {
            Some(keys) => list.under(wraps, keys),
            None => list,
        }
    }
}

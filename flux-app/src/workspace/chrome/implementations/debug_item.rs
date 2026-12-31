//! The debugging in the status bar: the debugger and the line the program stands at.

use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::Theme;
use crate::debug::actions::TogglePanel;
use crate::i18n::tr;
use crate::workspace::Workspace;
use crate::workspace::chrome::status_item;

impl Workspace {
    /// Only while something is debugged; a click brings the panel.
    pub(in crate::workspace::chrome) fn debug_item(
        &self,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let ui = Theme::ui(cx);
        let debugger = self.debug.debugger.read(cx);
        let session = debugger.session().filter(|_| debugger.is_live())?;
        let stands = session.looks_standing();
        let place = session.execution().filter(|_| stands).and_then(|(at, _)| {
            let name = at.path.file_name()?.to_string_lossy().into_owned();
            Some(format!("{name}:{}", at.line + 1))
        });
        let about = [
            session.adapter_name().to_string(),
            place.unwrap_or_else(|| session.words()),
        ];
        let known = about.into_iter().filter(|part| !part.is_empty());
        let words = known.collect::<Vec<_>>().join(" · ");
        let color = match stands {
            true => ui.warning,
            false => ui.text_muted,
        };
        Some(
            status_item("status-debug", ui)
                .tooltip(ui::tooltip(
                    tr("Debugger"),
                    ui::shortcut_for(&TogglePanel, cx),
                ))
                .on_click(cx.listener(|this, _, window, cx| this.show_debug_panel(window, cx)))
                .child(icon(IconName::Bug, color).size(px(13.)))
                .child(div().max_w(px(260.)).truncate().child(words))
                .into_any_element(),
        )
    }
}

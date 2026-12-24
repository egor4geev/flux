use gpui::{App, SharedString};

use crate::base::settings;
use crate::base::theme;
use crate::frame::ui::settings_look::FontKind;
use crate::i18n::tr;

impl FontKind {
    /// The id of its parameter.
    pub(in crate::frame::ui::settings_look) fn id(self) -> &'static str {
        match self {
            FontKind::Interface => "appearance.ui_font",
            FontKind::Code => "appearance.code_font",
        }
    }

    /// What the font Flux takes by itself is called.
    pub(in crate::frame::ui::settings_look) fn own_name(self) -> &'static str {
        match self {
            FontKind::Interface => tr("System font"),
            FontKind::Code => tr("Auto"),
        }
    }

    /// The font the user chose.
    pub(in crate::frame::ui::settings_look) fn chosen(self, cx: &App) -> Option<String> {
        let appearance = settings::appearance(cx);
        match self {
            FontKind::Interface => appearance.ui_font,
            FontKind::Code => appearance.code_font,
        }
    }

    /// The font in use.
    pub(in crate::frame::ui::settings_look) fn used(self) -> &'static str {
        match self {
            FontKind::Interface => theme::ui_font(),
            FontKind::Code => theme::code_font(),
        }
    }

    pub(in crate::frame::ui::settings_look) fn choose(
        self,
        family: Option<SharedString>,
        cx: &mut App,
    ) {
        let family = family.map(|family| family.to_string());
        settings::update_appearance(cx, |appearance| match self {
            FontKind::Interface => appearance.ui_font = family,
            FontKind::Code => appearance.code_font = family,
        });
        theme::apply_fonts(cx);
    }
}

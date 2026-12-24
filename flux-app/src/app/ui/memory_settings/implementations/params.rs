//! The parameter of Settings → Memory.

use gpui::App;

use crate::base::params::Param;
use crate::base::settings;
use crate::i18n::tr;

/// A new profile shows the memory in the status bar.
const SHOWN: bool = true;

pub(crate) fn params(cx: &App) -> Vec<Param> {
    vec![
        Param::switch(
            "memory.status_bar",
            tr("Memory in the status bar"),
            settings::memory_in_status_bar(cx),
            SHOWN,
            |on, _, cx| settings::set_memory_in_status_bar(on, cx),
        )
        .heading(tr("Status Bar"))
        .hint(tr(
            "Flux's memory in every window, updated every 5 seconds. A click opens this report.",
        ))
        .words(tr("ram megabytes heap")),
    ]
}

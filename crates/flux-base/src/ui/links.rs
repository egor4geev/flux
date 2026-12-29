//! Clickable text, window-specific activation and tooltip views.
//!
//! Plain web links of Markdown (`[text](https://…)`, `<https://…>`, a bare `https://…`) open in the
//! browser through [`open_url`].

mod structs {
    pub(super) mod file_opener;
    pub(super) mod link_tooltip;
    pub(super) mod window_store;
}
mod implementations {
    pub(super) mod clickable_text;
    pub(super) mod link_activation;
    pub(super) mod link_tooltip;
    pub(super) mod link_tooltips;
}

pub use implementations::clickable_text::{
    activate_target, clickable_text, clickable_text_laid, link_runs, linked_plain, target_tooltip,
};
pub use implementations::link_activation::{
    init, init_file_opener, open_file_link, open_url, store_of,
};
use implementations::link_tooltips::TOOLTIP_WIDTH;
pub use implementations::link_tooltips::{tooltip_view, url_tooltip};
use structs::link_tooltip::LinkTooltip;

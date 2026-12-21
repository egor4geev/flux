use gpui::Entity;

use crate::ui::view::TerminalView;

pub struct TerminalElement {
    pub(in crate::ui::element) view: Entity<TerminalView>,
}

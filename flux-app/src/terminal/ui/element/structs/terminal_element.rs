use gpui::Entity;

use crate::terminal::ui::view::TerminalView;

pub struct TerminalElement {
    pub(in crate::terminal::ui::element) view: Entity<TerminalView>,
}

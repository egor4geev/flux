use crate::base::theme::UiColors;
use crate::frame::start_screen::display_name;
use crate::project::ui::popup::{Project, Row, head_branch, hue, initials};

impl Project {
    pub(in crate::project::ui::popup) fn new(row: Row, ui: &UiColors) -> Self {
        let name = display_name(&row.path);
        Self {
            initials: initials(&name),
            hue: hue(&row.path, ui),
            branch: head_branch(&row.path),
            name,
            path: row.path,
            current: row.current,
            open_elsewhere: row.open_elsewhere,
        }
    }
}

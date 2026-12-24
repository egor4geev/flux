use gpui::{AnyElement, FocusHandle, SharedString};

use crate::icons::IconName;
use crate::ui::sheet::{OnClick, SheetButton, SheetTone};

/// A dialog being put together; [`Sheet::draw`] draws it.
pub struct Sheet {
    pub(in crate::ui::sheet) icon: IconName,
    pub(in crate::ui::sheet) title: SharedString,
    pub(in crate::ui::sheet) tone: SheetTone,
    pub(in crate::ui::sheet) width: f32,
    /// The key context of the dialog's own keys, and what has the focus while no field or control does.
    pub(in crate::ui::sheet) keys: Option<(&'static str, FocusHandle)>,
    pub(in crate::ui::sheet) body: Vec<AnyElement>,
    /// The left end of the strip of buttons.
    pub(in crate::ui::sheet) aside: Option<AnyElement>,
    pub(in crate::ui::sheet) buttons: Vec<SheetButton>,
    pub(in crate::ui::sheet) on_close: Option<OnClick>,
}

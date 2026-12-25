use gpui::{Entity, FocusHandle, WeakEntity};

use crate::ui::dialog::DialogFrame;
use crate::view::PluginView;
use crate::{PluginStore, ToolKey};

/// A plugin's dialog, or its large window, in its frame.
pub struct PluginDialog {
    pub(in crate::ui::dialog) key: ToolKey,
    pub(in crate::ui::dialog) frame: DialogFrame,
    pub(in crate::ui::dialog) plugins: WeakEntity<PluginStore>,
    pub(in crate::ui::dialog) view: Entity<PluginView>,
    /// The dialog's own focus: the view's fields are inside it, so the window's modal layer knows
    /// the keyboard is the dialog's whichever field has it.
    pub(in crate::ui::dialog) focus_handle: FocusHandle,
    /// Just opened: the first field takes the keyboard once the plugin's view is there (on a
    /// frame — focus events don't come to a window that isn't active).
    pub(in crate::ui::dialog) focus_first: bool,
    /// Closed: the plugin has heard it.
    pub(in crate::ui::dialog) closed: bool,
}

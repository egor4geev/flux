use std::path::PathBuf;
use std::rc::Rc;

use gpui::{FocusHandle, ScrollHandle, SharedString};

use crate::base::components::Segments;
use crate::run::model::toolbar::{ConfigBook, ConfigFault};
use crate::run::ui::toolbar::structs::config_fields::ConfigFields;

/// Sheet modal for creating, editing, previewing, and deleting `.flux/run.toml` configurations.
pub(crate) struct RunConfigModal {
    pub(in crate::run::ui::toolbar) project_root: PathBuf,
    /// The configurations and what has been changed in them; none until the files are read.
    pub(in crate::run::ui::toolbar) book: Option<ConfigBook>,
    /// The form of the one chosen in the list.
    pub(in crate::run::ui::toolbar) fields: Option<ConfigFields>,
    /// The file can't be read: nothing is changed over it.
    pub(in crate::run::ui::toolbar) blocked: bool,
    /// The file is being written.
    pub(in crate::run::ui::toolbar) writing: bool,
    /// The question about the changes is open.
    pub(in crate::run::ui::toolbar) asking: bool,
    /// Why the one in the form can't be saved.
    pub(in crate::run::ui::toolbar) fault: Option<ConfigFault>,
    /// What is wrong with the file.
    pub(in crate::run::ui::toolbar) error_message: Option<SharedString>,
    pub(in crate::run::ui::toolbar) kind_segments: Rc<Segments>,
    pub(in crate::run::ui::toolbar) sidebar_scroll: ScrollHandle,
    pub(in crate::run::ui::toolbar) form_scroll: ScrollHandle,
    pub(in crate::run::ui::toolbar) focus_handle: FocusHandle,
}

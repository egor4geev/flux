//! "Start a New Project" (release 0.10.0): the name, the folder, the preset and the first task on the left, the files it
//! will write on the right.
//!
//! The form writes the project itself ([`write`](crate::project::services::new_project::write)) and then says so with
//! a [`CreatedProject`]; the window opens it. Until it is open the form stays, so that a question answered with
//! "Cancel" loses neither the folder nor the first task.

/// The enums, one per file.
mod enums {
    pub(super) mod phase;
    pub(super) mod stop;
}
/// The structs, one per file.
mod structs {
    pub(super) mod created_project;
    pub(super) mod first_task;
    pub(super) mod new_project_form;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    mod creating;
    mod drawing;
    mod fields;
    mod keys;
    mod messages;
    mod new_project_form;
    mod parts;
    mod preset_menu;
    mod preview;
    mod stop;
}

pub(crate) use structs::created_project::CreatedProject;
pub(crate) use structs::first_task::FirstTask;
pub(crate) use structs::new_project_form::NewProjectForm;

use enums::phase::Phase;
use enums::stop::Stop;

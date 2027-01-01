use std::path::PathBuf;

#[derive(Debug, Clone)]
pub(in crate::model::factory) struct SessionPolicy {
    pub(in crate::model::factory) configured_sandbox: String,
    pub(in crate::model::factory) configured_approval: String,
    pub(in crate::model::factory) image_generation: bool,
    pub(in crate::model::factory) additional_dirs: Vec<PathBuf>,
    pub(in crate::model::factory) strip_user_extra_args: bool,
    pub(in crate::model::factory) read_only_forced: bool,
    pub(in crate::model::factory) approvals_refused: bool,
}

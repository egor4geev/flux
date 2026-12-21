use std::sync::Arc;

use crate::services::video::windows::Shared;

pub(in crate::services::video) struct Player {
    pub(in crate::services::video::windows) shared: Arc<Shared>,
}

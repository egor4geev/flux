use std::sync::Arc;

use crate::services::video::macos::{Av, Shared};

pub(in crate::services::video) struct Player {
    pub(in crate::services::video::macos) shared: Arc<Shared>,
    pub(in crate::services::video::macos) av: Arc<Av>,
}

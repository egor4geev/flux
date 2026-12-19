use std::collections::VecDeque;

use crate::model::engine::ServiceCommand;

pub(in crate::model::engine) struct ServiceMailbox {
    pub(in crate::model::engine) queue: VecDeque<ServiceCommand>,
    pub(in crate::model::engine) shutdown: bool,
}

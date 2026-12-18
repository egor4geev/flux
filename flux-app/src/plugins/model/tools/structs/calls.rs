use std::collections::HashMap;

use crate::plugins::model::tools::Route;

/// Where each call in progress came from, by its id: the plugin's answer and card go there.
#[derive(Default)]
pub(in crate::plugins::model::tools) struct Calls(
    pub(in crate::plugins::model::tools) HashMap<u64, Route>,
);

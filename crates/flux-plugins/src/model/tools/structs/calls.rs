use std::collections::HashMap;

use crate::model::tools::Route;

/// Where each call in progress came from, by its id: the plugin's answer and card go there.
#[derive(Default)]
pub(in crate::model::tools) struct Calls(pub(in crate::model::tools) HashMap<u64, Route>);

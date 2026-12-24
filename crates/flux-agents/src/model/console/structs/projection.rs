use std::collections::{HashMap, HashSet};
use std::time::SystemTime;

use crate::model::console::{SessionNode, TreeOptions};
use crate::model::history::ChatFolder;

/// What every part of the list reads: the sessions, their folders and what is open.
pub(in crate::model::console) struct Projection<'a> {
    pub(in crate::model::console) folders: &'a [ChatFolder],
    pub(in crate::model::console) nodes: &'a [SessionNode],
    pub(in crate::model::console) opts: &'a TreeOptions,
    pub(in crate::model::console) now: SystemTime,
    pub(in crate::model::console) valid_folders: HashSet<&'a str>,
    pub(in crate::model::console) folder_names: HashMap<&'a str, &'a str>,
    pub(in crate::model::console) title_by_sid: HashMap<&'a str, &'a str>,
    /// Something is typed into the search: the matches show whatever is collapsed.
    pub(in crate::model::console) searching: bool,
}

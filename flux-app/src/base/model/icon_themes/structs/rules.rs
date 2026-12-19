use std::collections::HashMap;

use crate::base::model::icon_themes::Entry;

/// File names, name prefixes and extensions → icons; all keys in lowercase.
#[derive(Debug, Clone, Default)]
pub(in crate::base::model::icon_themes) struct Rules {
    pub(in crate::base::model::icon_themes) file_names: HashMap<String, Entry>,
    /// Language plugins' file name patterns, in the plugins' order: the longest that matches wins,
    /// between equal ones the later plugin's (as languages pick theirs).
    pub(in crate::base::model::icon_themes) patterns: Vec<(String, Entry)>,
    /// Longest first: the first that matches wins.
    pub(in crate::base::model::icon_themes) prefixes: Vec<(String, Entry)>,
    pub(in crate::base::model::icon_themes) extensions: HashMap<String, Entry>,
    /// The most dots in an extension (`tar.gz` has one): how far back a name is looked at.
    pub(in crate::base::model::icon_themes) extension_dots: usize,
}

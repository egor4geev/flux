use std::path::Path;

use globset::GlobBuilder;
use lsp_types::{FileChangeType, GlobPattern, OneOf, WatchKind};

use crate::position::path_from_uri;
use crate::services::watch::Watcher;

impl Watcher {
    pub(in crate::services::watch) fn new(watcher: lsp_types::FileSystemWatcher) -> Option<Self> {
        let kind = watcher.kind.unwrap_or(WatchKind::all());
        let (pattern, base) = match watcher.glob_pattern {
            GlobPattern::String(pattern) => (pattern, None),
            GlobPattern::Relative(relative) => {
                let uri = match &relative.base_uri {
                    OneOf::Left(folder) => &folder.uri,
                    OneOf::Right(uri) => uri,
                };
                (relative.pattern, Some(path_from_uri(uri)?))
            }
        };
        let relative = base.is_none() && !pattern.starts_with('/');
        let glob = GlobBuilder::new(&pattern)
            .literal_separator(true)
            .backslash_escape(true)
            .empty_alternates(true)
            .build()
            .ok()?
            .compile_matcher();
        Some(Self {
            glob,
            base,
            relative,
            kind,
        })
    }

    pub(in crate::services::watch) fn matches(
        &self,
        path: &Path,
        change: FileChangeType,
        root: &Path,
    ) -> bool {
        let wanted = match change {
            FileChangeType::CREATED => WatchKind::Create,
            FileChangeType::DELETED => WatchKind::Delete,
            _ => WatchKind::Change,
        };
        if !self.kind.contains(wanted) {
            return false;
        }
        match &self.base {
            Some(base) => path
                .strip_prefix(base)
                .is_ok_and(|under| self.glob.is_match(under)),
            None => {
                self.glob.is_match(path)
                    || (self.relative
                        && path
                            .strip_prefix(root)
                            .is_ok_and(|under| self.glob.is_match(under)))
            }
        }
    }
}

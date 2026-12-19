use std::collections::HashSet;

use crate::git::Change;
use crate::git::model::commit::panel::{
    DirTree, GroupKind, Row, RowKey, RowKind, file_row, split_relative,
};

impl DirTree {
    pub(in crate::git::model::commit::panel) fn build(changes: &[Change], files: &[usize]) -> Self {
        let mut root = DirTree::default();
        for &index in files {
            let mut node = &mut root;
            let parts: Vec<&str> = changes[index].relative.split('/').collect();
            for part in &parts[..parts.len() - 1] {
                node = node.dirs.entry(part.to_string()).or_default();
            }
            node.files.push(index);
        }
        root
    }

    /// Every file inside, at any depth.
    fn all_files(&self) -> Vec<usize> {
        let mut files = self.files.clone();
        for dir in self.dirs.values() {
            files.extend(dir.all_files());
        }
        files
    }

    /// Rows for the directories (first, natural order) and the files of this node.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::git::model::commit::panel) fn emit(
        &self,
        changes: &[Change],
        repo: usize,
        group: GroupKind,
        prefix: &str,
        depth: usize,
        collapsed: &HashSet<RowKey>,
        rows: &mut Vec<Row>,
    ) {
        let mut dirs: Vec<(&String, &DirTree)> = self.dirs.iter().collect();
        dirs.sort_by(|a, b| flux_fs::compare_names(a.0, b.0));
        for (name, dir) in dirs {
            // A chain of directories with a single child directory and no files is one row.
            let mut label = name.clone();
            let mut node = dir;
            while node.files.is_empty() && node.dirs.len() == 1 {
                let (child, next) = node.dirs.iter().next().expect("one child");
                label = format!("{label}/{child}");
                node = next;
            }
            let path = if prefix.is_empty() {
                label.clone()
            } else {
                format!("{prefix}/{label}")
            };
            let key = RowKey::Dir(repo, group, path.clone());
            let expanded = !collapsed.contains(&key);
            rows.push(Row {
                key,
                depth,
                kind: RowKind::Dir { label },
                files: node.all_files(),
                expanded,
            });
            if expanded {
                node.emit(changes, repo, group, &path, depth + 1, collapsed, rows);
            }
        }
        let mut files = self.files.clone();
        files.sort_by(|&a, &b| {
            flux_fs::compare_names(
                split_relative(&changes[a].relative).1,
                split_relative(&changes[b].relative).1,
            )
        });
        for index in files {
            let name = split_relative(&changes[index].relative).1;
            rows.push(file_row(changes, index, name, None, depth));
        }
    }
}

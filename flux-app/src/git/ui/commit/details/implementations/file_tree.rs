//! The changed files as a tree: rows, depths, a directory's rows.

use std::collections::HashSet;
use std::ops::Range;

use crate::git::ui::commit::details::{Node, Row};

pub(in crate::git::ui::commit::details) fn row_depth(row: &Row) -> usize {
    match row {
        Row::Dir { depth, .. } | Row::File { depth, .. } => *depth,
    }
}

/// The rows of a tree of paths (sorted): directories first, chains of single directories joined.
pub(in crate::git::ui::commit::details) fn tree_rows(
    paths: &[&str],
    collapsed: &HashSet<String>,
) -> Vec<Row> {
    let mut root = Node::default();
    for (index, path) in paths.iter().enumerate() {
        let mut node = &mut root;
        let mut parts: Vec<&str> = path.split('/').collect();
        parts.pop();
        for part in parts {
            node = node.dirs.entry(part.to_string()).or_default();
        }
        node.files.push(index);
    }
    let mut rows = Vec::new();
    push_node(&root, "", 0, paths, collapsed, &mut rows);
    rows
}

fn push_node(
    node: &Node,
    prefix: &str,
    depth: usize,
    paths: &[&str],
    collapsed: &HashSet<String>,
    rows: &mut Vec<Row>,
) {
    for (name, mut child) in &node.dirs {
        let mut label = name.clone();
        let mut path = format!("{prefix}{name}");
        while child.files.is_empty() && child.dirs.len() == 1 {
            let (next, grandchild) = child.dirs.iter().next().expect("one directory");
            label = format!("{label}/{next}");
            path = format!("{path}/{next}");
            child = grandchild;
        }
        let expanded = !collapsed.contains(&path);
        rows.push(Row::Dir {
            path: path.clone(),
            label,
            depth,
            expanded,
        });
        if expanded {
            push_node(
                child,
                &format!("{path}/"),
                depth + 1,
                paths,
                collapsed,
                rows,
            );
        }
    }
    let mut files = node.files.clone();
    files.sort_by(|a, b| flux_fs::compare_names(file_name(paths[*a]), file_name(paths[*b])));
    rows.extend(files.into_iter().map(|index| Row::File { index, depth }));
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Where the rows under directory `dir` are (for `motion::Disclosure`): `None` when it is closed
/// or gone.
pub(in crate::git::ui::commit::details) fn children_rows(
    rows: &[Row],
    dir: &str,
) -> Option<Range<usize>> {
    let index = rows
        .iter()
        .position(|row| matches!(row, Row::Dir { path, .. } if path == dir))?;
    let Row::Dir {
        depth,
        expanded: true,
        ..
    } = &rows[index]
    else {
        return None;
    };
    let end = rows[index + 1..]
        .iter()
        .position(|row| row_depth(row) <= *depth)
        .map_or(rows.len(), |count| index + 1 + count);
    Some(index + 1..end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trees_join_single_directories() {
        let paths = ["a/b/c/x.rs", "a/b/c/y.rs", "a/z.rs", "top.rs"];
        let rows = tree_rows(&paths, &HashSet::new());
        let labels: Vec<String> = rows
            .iter()
            .map(|row| match row {
                Row::Dir { label, depth, .. } => format!("{depth}:{label}/"),
                Row::File { index, depth } => format!("{depth}:{}", paths[*index]),
            })
            .collect();
        assert_eq!(
            labels,
            [
                "0:a/",
                "1:b/c/",
                "2:a/b/c/x.rs",
                "2:a/b/c/y.rs",
                "1:a/z.rs",
                "0:top.rs"
            ]
        );
        let collapsed = HashSet::from(["a".to_string()]);
        assert_eq!(tree_rows(&paths, &collapsed).len(), 2);
    }

    #[test]
    fn a_directory_s_rows_are_the_deeper_ones_after_it() {
        let paths = ["a/b/c/x.rs", "a/b/c/y.rs", "a/z.rs", "top.rs"];
        let rows = tree_rows(&paths, &HashSet::new());
        // a/ · b/c/ · x.rs · y.rs · z.rs · top.rs
        assert_eq!(children_rows(&rows, "a"), Some(1..5));
        assert_eq!(children_rows(&rows, "a/b/c"), Some(2..4));
        assert_eq!(children_rows(&rows, "top.rs"), None);
        let rows = tree_rows(&paths, &HashSet::from(["a/b/c".to_string()]));
        assert_eq!(children_rows(&rows, "a/b/c"), None, "a closed directory");
        assert_eq!(children_rows(&rows, "a"), Some(1..3));
    }
}

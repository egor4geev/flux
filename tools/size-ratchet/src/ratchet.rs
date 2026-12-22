//! The baseline and the rule: every file over `FILE_LIMIT` lines and every function over
//! `FN_LIMIT` lines has an entry; an entry may stay or shrink, never grow; nothing new goes over.
//!
//! `reconcile` computes the baseline the tree should have. `check` fails on a problem or when the
//! checked-in baseline differs from it (a looser, stale entry); `update` writes it.
//!
//! Identity across moves:
//! - a function is matched by its file and name first, then by its name alone among the entries
//!   left — a function moved to another file or crate under the same name keeps its entry;
//! - a file is matched by its path only; a move or rename is explicit (`--move-file OLD=NEW`), and so
//!   is a renamed function (`--move-fn OLD=NEW`). A move hands over the old entry's allowance, minus
//!   what's left of the old file or function: the code that moved may not grow on the way.

use std::collections::BTreeMap;

use crate::scan::FileScan;

pub const FILE_LIMIT: usize = 1000;
pub const FN_LIMIT: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    File,
    Fn,
}

/// A line of the baseline: `file` entries have an empty `name`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    pub path: String,
    pub kind: Kind,
    pub name: String,
    pub lines: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    NewFile {
        path: String,
        lines: usize,
    },
    GrownFile {
        path: String,
        lines: usize,
        allowed: usize,
    },
    NewFn {
        path: String,
        name: String,
        line: usize,
        lines: usize,
    },
    GrownFn {
        path: String,
        name: String,
        line: usize,
        lines: usize,
        allowed: usize,
    },
    BadMove(String),
}

/// `[PATH#]NAME` of a function, or a path of a file.
#[derive(Clone, Debug, Default)]
pub struct Moves {
    pub files: Vec<(String, String)>,
    pub fns: Vec<(FnSpec, FnSpec)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FnSpec {
    pub path: Option<String>,
    pub name: String,
}

impl FnSpec {
    pub fn parse(text: &str) -> FnSpec {
        match text.split_once('#') {
            Some((path, name)) => FnSpec {
                path: Some(path.into()),
                name: name.into(),
            },
            None => FnSpec {
                path: None,
                name: text.into(),
            },
        }
    }

    fn matches(&self, path: &str, name: &str) -> bool {
        self.name == name && self.path.as_deref().is_none_or(|p| p == path)
    }
}

/// The tree: each first-party Rust file by its path from the repository's root.
pub type Tree = BTreeMap<String, FileScan>;

/// A function over the limit in the tree.
#[derive(Clone, Debug)]
struct Big {
    path: String,
    name: String,
    line: usize,
    lines: usize,
}

/// The baseline the tree should have, and what keeps it from having one.
pub fn reconcile(baseline: &[Entry], tree: &Tree, moves: &Moves) -> (Vec<Entry>, Vec<Problem>) {
    let mut entries = Vec::new();
    let mut problems = Vec::new();
    files(baseline, tree, &moves.files, &mut entries, &mut problems);
    functions(baseline, tree, &moves.fns, &mut entries, &mut problems);
    entries.sort();
    (entries, problems)
}

/// Every file and function over the limits, as they are: the first baseline.
pub fn snapshot(tree: &Tree) -> Vec<Entry> {
    let mut entries = Vec::new();
    for (path, scan) in tree {
        if scan.lines > FILE_LIMIT && !scan.data_only {
            entries.push(file_entry(path, scan.lines));
        }
        for f in scan.functions.iter().filter(|f| f.lines > FN_LIMIT) {
            entries.push(fn_entry(path, &f.name, f.lines));
        }
    }
    entries.sort();
    entries
}

fn files(
    baseline: &[Entry],
    tree: &Tree,
    moves: &[(String, String)],
    entries: &mut Vec<Entry>,
    problems: &mut Vec<Problem>,
) {
    let allowed: BTreeMap<&str, usize> = baseline
        .iter()
        .filter(|e| e.kind == Kind::File)
        .map(|e| (e.path.as_str(), e.lines))
        .collect();
    let mut new = BTreeMap::new();
    for (path, scan) in tree {
        if scan.lines <= FILE_LIMIT || scan.data_only {
            continue;
        }
        match allowed.get(path.as_str()) {
            Some(&allowed) if scan.lines > allowed => problems.push(Problem::GrownFile {
                path: path.clone(),
                lines: scan.lines,
                allowed,
            }),
            Some(_) => entries.push(file_entry(path, scan.lines)),
            None => {
                new.insert(path.clone(), scan.lines);
            }
        }
    }
    for (old, targets) in group(moves) {
        let Some(&allowance) = allowed.get(old.as_str()) else {
            problems.push(Problem::BadMove(format!(
                "{old} has no entry in the baseline"
            )));
            continue;
        };
        let left = tree.get(&old).map_or(0, |scan| scan.lines);
        let mut moved = 0;
        for target in &targets {
            match new.remove(target) {
                Some(lines) => {
                    moved += lines;
                    entries.push(file_entry(target, lines));
                }
                None => problems.push(Problem::BadMove(format!(
                    "{target} is not a new file over {FILE_LIMIT} lines"
                ))),
            }
        }
        if left + moved > allowance {
            problems.push(Problem::BadMove(format!(
                "{old} → {}: {moved} lines moved + {left} left = {}, more than its {allowance}",
                targets.join(", "),
                left + moved
            )));
        }
    }
    for (path, lines) in new {
        problems.push(Problem::NewFile { path, lines });
    }
}

fn functions(
    baseline: &[Entry],
    tree: &Tree,
    moves: &[(FnSpec, FnSpec)],
    entries: &mut Vec<Entry>,
    problems: &mut Vec<Problem>,
) {
    let big: Vec<Big> = tree
        .iter()
        .flat_map(|(path, scan)| {
            scan.functions
                .iter()
                .filter(|f| f.lines > FN_LIMIT)
                .map(|f| Big {
                    path: path.clone(),
                    name: f.name.clone(),
                    line: f.line,
                    lines: f.lines,
                })
        })
        .collect();
    let old: Vec<&Entry> = baseline.iter().filter(|e| e.kind == Kind::Fn).collect();
    // Pairs of (function, entry index); the same file and name first, then the name alone.
    let mut paired: Vec<(Big, usize)> = Vec::new();
    let all = (0..old.len()).collect();
    let (rest, free) = pair(
        big,
        all,
        &mut paired,
        |b, &i| b.name == old[i].name && b.path == old[i].path,
        &old,
    );
    let (mut rest, free) = pair(rest, free, &mut paired, |b, &i| b.name == old[i].name, &old);
    for (big, i) in &paired {
        if big.lines > old[*i].lines {
            problems.push(Problem::GrownFn {
                path: big.path.clone(),
                name: big.name.clone(),
                line: big.line,
                lines: big.lines,
                allowed: old[*i].lines,
            });
        } else {
            entries.push(fn_entry(&big.path, &big.name, big.lines));
        }
    }
    for (source, targets) in group(moves) {
        let found: Vec<usize> = free
            .iter()
            .chain(paired.iter().map(|(_, i)| i))
            .copied()
            .filter(|&i| source.matches(&old[i].path, &old[i].name))
            .collect();
        let [i] = found[..] else {
            let why = if found.is_empty() {
                "has no entry in the baseline"
            } else {
                "is ambiguous: add its path, PATH#NAME"
            };
            problems.push(Problem::BadMove(format!("function {} {why}", source.name)));
            continue;
        };
        let left = left_of(tree, &paired, old[i], i);
        let mut moved = 0;
        for target in &targets {
            let (hit, keep): (Vec<Big>, Vec<Big>) = rest
                .into_iter()
                .partition(|b| target.matches(&b.path, &b.name));
            rest = keep;
            if hit.is_empty() {
                problems.push(Problem::BadMove(format!(
                    "{} is not a new function over {FN_LIMIT} lines",
                    target.name
                )));
            }
            for big in hit {
                moved += big.lines;
                entries.push(fn_entry(&big.path, &big.name, big.lines));
            }
        }
        if left + moved > old[i].lines {
            problems.push(Problem::BadMove(format!(
                "{} → {}: {moved} lines moved + {left} left = {}, more than its {}",
                old[i].name,
                targets
                    .iter()
                    .map(|t| t.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                left + moved,
                old[i].lines
            )));
        }
    }
    for big in rest {
        problems.push(Problem::NewFn {
            path: big.path,
            name: big.name,
            line: big.line,
            lines: big.lines,
        });
    }
}

/// What's left of a moved function: its paired namesake, or the function of that file and name.
fn left_of(tree: &Tree, paired: &[(Big, usize)], entry: &Entry, index: usize) -> usize {
    if let Some((big, _)) = paired.iter().find(|(_, i)| *i == index) {
        return big.lines;
    }
    tree.get(&entry.path)
        .and_then(|scan| scan.functions.iter().find(|f| f.name == entry.name))
        .map_or(0, |f| f.lines)
}

/// Pairs functions with free entries in groups of `same`: the largest function with the largest
/// allowance, so duplicates (a function per `cfg`) pair the way most likely to pass. Returns the
/// functions and entries left.
fn pair(
    big: Vec<Big>,
    free: Vec<usize>,
    paired: &mut Vec<(Big, usize)>,
    same: impl Fn(&Big, &usize) -> bool,
    old: &[&Entry],
) -> (Vec<Big>, Vec<usize>) {
    let mut free = free;
    free.sort_by_key(|&i| std::cmp::Reverse(old[i].lines));
    let mut big = big;
    big.sort_by_key(|b| std::cmp::Reverse(b.lines));
    let mut rest = Vec::new();
    for b in big {
        match free.iter().position(|i| same(&b, i)) {
            Some(at) => paired.push((b, free.remove(at))),
            None => rest.push(b),
        }
    }
    (rest, free)
}

fn group<K: Clone + PartialEq, V: Clone>(moves: &[(K, V)]) -> Vec<(K, Vec<V>)> {
    let mut groups: Vec<(K, Vec<V>)> = Vec::new();
    for (from, to) in moves {
        match groups.iter_mut().find(|(k, _)| k == from) {
            Some((_, targets)) => targets.push(to.clone()),
            None => groups.push((from.clone(), vec![to.clone()])),
        }
    }
    groups
}

fn file_entry(path: &str, lines: usize) -> Entry {
    Entry {
        path: path.into(),
        kind: Kind::File,
        name: String::new(),
        lines,
    }
}

fn fn_entry(path: &str, name: &str, lines: usize) -> Entry {
    Entry {
        path: path.into(),
        kind: Kind::Fn,
        name: name.into(),
        lines,
    }
}

/// The baseline's text: a header, then a line an entry, tab-separated —
/// `file<TAB>LINES<TAB>PATH` and `fn<TAB>LINES<TAB>PATH<TAB>NAME`.
pub fn format(entries: &[Entry], header: &str) -> String {
    let mut out = String::from(header);
    for e in entries {
        match e.kind {
            Kind::File => out.push_str(&format!("file\t{}\t{}\n", e.lines, e.path)),
            Kind::Fn => out.push_str(&format!("fn\t{}\t{}\t{}\n", e.lines, e.path, e.name)),
        }
    }
    out
}

pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        let bad = || {
            format!(
                "line {}: expected `file LINES PATH` or `fn LINES PATH NAME`",
                n + 1
            )
        };
        let lines = fields.get(1).and_then(|l| l.parse().ok()).ok_or_else(bad)?;
        entries.push(match fields[..] {
            ["file", _, path] => file_entry(path, lines),
            ["fn", _, path, name] => fn_entry(path, name, lines),
            _ => return Err(bad()),
        });
    }
    entries.sort();
    Ok(entries)
}

#[cfg(test)]
#[path = "ratchet_tests.rs"]
mod tests;

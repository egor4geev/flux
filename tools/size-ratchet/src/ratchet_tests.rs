use super::*;
use crate::scan::Function;

/// A file of `lines` lines with functions `(name, lines)`.
fn file(lines: usize, functions: &[(&str, usize)]) -> FileScan {
    FileScan {
        lines,
        data_only: false,
        functions: functions
            .iter()
            .map(|&(name, lines)| Function {
                name: name.into(),
                line: 1,
                lines,
            })
            .collect(),
    }
}

fn tree(files: Vec<(&str, FileScan)>) -> Tree {
    files.into_iter().map(|(p, s)| (p.to_string(), s)).collect()
}

fn base(text: &str) -> Vec<Entry> {
    parse(&text.replace(" | ", "\t")).expect("baseline parses")
}

fn run(baseline: &str, tree: &Tree, moves: &Moves) -> (Vec<Entry>, Vec<Problem>) {
    reconcile(&base(baseline), tree, moves)
}

#[test]
fn entries_shrink_and_drop_below_the_limits() {
    let tree = tree(vec![
        ("a.rs", file(1500, &[("A::f", 150), ("small", 80)])),
        ("b.rs", file(900, &[])),
    ]);
    let baseline =
        "file | 1600 | a.rs\nfile | 1100 | b.rs\nfn | 160 | a.rs | A::f\nfn | 120 | a.rs | small\n";
    let (entries, problems) = run(baseline, &tree, &Moves::default());
    assert_eq!(problems, []);
    assert_eq!(
        entries,
        base("file | 1500 | a.rs\nfn | 150 | a.rs | A::f\n")
    );
}

#[test]
fn growth_and_new_items_are_problems() {
    let tree = tree(vec![
        ("a.rs", file(1601, &[("A::f", 161), ("g", 101)])),
        ("new.rs", file(1001, &[])),
        (
            "table.rs",
            FileScan {
                lines: 5000,
                data_only: true,
                functions: vec![],
            },
        ),
    ]);
    let (_, problems) = run(
        "file | 1600 | a.rs\nfn | 160 | a.rs | A::f\n",
        &tree,
        &Moves::default(),
    );
    assert_eq!(
        problems,
        [
            Problem::GrownFile {
                path: "a.rs".into(),
                lines: 1601,
                allowed: 1600
            },
            Problem::NewFile {
                path: "new.rs".into(),
                lines: 1001
            },
            Problem::GrownFn {
                path: "a.rs".into(),
                name: "A::f".into(),
                line: 1,
                lines: 161,
                allowed: 160
            },
            Problem::NewFn {
                path: "a.rs".into(),
                name: "g".into(),
                line: 1,
                lines: 101
            },
        ]
    );
}

#[test]
fn a_function_moved_under_its_name_keeps_its_entry() {
    let tree = tree(vec![
        ("old.rs", file(500, &[])),
        (
            "crates/agents/new.rs",
            file(700, &[("Transcript::render", 300)]),
        ),
    ]);
    let baseline = "fn | 320 | old.rs | Transcript::render\n";
    let (entries, problems) = run(baseline, &tree, &Moves::default());
    assert_eq!(problems, []);
    assert_eq!(
        entries,
        base("fn | 300 | crates/agents/new.rs | Transcript::render\n")
    );
    // Grown on the way: still a problem.
    let tree2 = tree_with("crates/agents/new.rs", &[("Transcript::render", 321)]);
    let (_, problems) = run(baseline, &tree2, &Moves::default());
    assert!(matches!(
        problems[..],
        [Problem::GrownFn { allowed: 320, .. }]
    ));
}

fn tree_with(path: &str, functions: &[(&str, usize)]) -> Tree {
    tree(vec![(path, file(500, functions))])
}

#[test]
fn a_namesake_in_its_own_file_comes_first() {
    // Two `tests::roundtrip`; the one in b.rs still exists, so a new one in c.rs can't take its
    // entry, while a.rs's vanished one hands its entry over.
    let tree = tree(vec![
        ("b.rs", file(500, &[("tests::roundtrip", 140)])),
        ("c.rs", file(500, &[("tests::roundtrip", 110)])),
    ]);
    let baseline = "fn | 120 | a.rs | tests::roundtrip\nfn | 150 | b.rs | tests::roundtrip\n";
    let (entries, problems) = run(baseline, &tree, &Moves::default());
    assert_eq!(problems, []);
    assert_eq!(
        entries,
        base("fn | 140 | b.rs | tests::roundtrip\nfn | 110 | c.rs | tests::roundtrip\n")
    );
    let tree = tree_with("c.rs", &[("tests::roundtrip", 130)]);
    let mut both = tree;
    both.insert("b.rs".into(), file(500, &[("tests::roundtrip", 140)]));
    let (_, problems) = run(baseline, &both, &Moves::default());
    assert!(matches!(
        problems[..],
        [Problem::GrownFn {
            lines: 130,
            allowed: 120,
            ..
        }]
    ));
}

#[test]
fn a_moved_file_takes_over_the_allowance_without_growing() {
    let baseline = "file | 7000 | src/claude_transcript.rs\n";
    let moved = tree(vec![("src/agents/transcript.rs", file(6990, &[]))]);
    let (_, problems) = run(baseline, &moved, &Moves::default());
    assert_eq!(
        problems,
        [Problem::NewFile {
            path: "src/agents/transcript.rs".into(),
            lines: 6990
        }]
    );

    let moves = Moves {
        files: vec![(
            "src/claude_transcript.rs".into(),
            "src/agents/transcript.rs".into(),
        )],
        fns: vec![],
    };
    let (entries, problems) = run(baseline, &moved, &moves);
    assert_eq!(problems, []);
    assert_eq!(entries, base("file | 6990 | src/agents/transcript.rs\n"));

    let grown = tree(vec![("src/agents/transcript.rs", file(7001, &[]))]);
    let (_, problems) = run(baseline, &grown, &moves);
    assert!(matches!(problems[..], [Problem::BadMove(_)]));
}

#[test]
fn a_split_file_counts_what_is_left_in_the_old_one() {
    let baseline = "file | 5000 | w.rs\n";
    let moves = Moves {
        files: vec![
            ("w.rs".into(), "tabs.rs".into()),
            ("w.rs".into(), "panels.rs".into()),
        ],
        fns: vec![],
    };
    let split = tree(vec![
        ("w.rs", file(800, &[])),
        ("tabs.rs", file(2000, &[])),
        ("panels.rs", file(2100, &[])),
    ]);
    let (entries, problems) = run(baseline, &split, &moves);
    assert_eq!(problems, []);
    assert_eq!(
        entries,
        base("file | 2100 | panels.rs\nfile | 2000 | tabs.rs\n")
    );

    let over = tree(vec![
        ("w.rs", file(1200, &[])),
        ("tabs.rs", file(2000, &[])),
        ("panels.rs", file(2100, &[])),
    ]);
    let (_, problems) = run(baseline, &over, &moves);
    assert!(
        matches!(problems[..], [Problem::BadMove(_)]),
        "{problems:?}"
    );
}

#[test]
fn a_renamed_function_needs_an_explicit_move() {
    let baseline = "fn | 600 | w.rs | Workspace::render\n";
    let renamed = tree(vec![(
        "w.rs",
        file(
            500,
            &[("Workspace::render", 90), ("Workspace::render_tabs", 300)],
        ),
    )]);
    let (_, problems) = run(baseline, &renamed, &Moves::default());
    assert!(
        matches!(&problems[..], [Problem::NewFn { name, .. }] if name == "Workspace::render_tabs")
    );

    let moves = Moves {
        files: vec![],
        fns: vec![(
            FnSpec::parse("Workspace::render"),
            FnSpec::parse("w.rs#Workspace::render_tabs"),
        )],
    };
    let (entries, problems) = run(baseline, &renamed, &moves);
    assert_eq!(problems, []);
    assert_eq!(entries, base("fn | 300 | w.rs | Workspace::render_tabs\n"));

    // The old function kept 400 lines: 400 + 300 is more than its 600.
    let both = tree(vec![(
        "w.rs",
        file(
            500,
            &[("Workspace::render", 400), ("Workspace::render_tabs", 300)],
        ),
    )]);
    let (_, problems) = run(baseline, &both, &moves);
    assert!(
        matches!(problems[..], [Problem::BadMove(_)]),
        "{problems:?}"
    );
}

#[test]
fn moves_from_nowhere_are_refused() {
    let t = tree(vec![("n.rs", file(1500, &[("f", 200)]))]);
    let moves = Moves {
        files: vec![("gone.rs".into(), "n.rs".into())],
        fns: vec![(FnSpec::parse("gone"), FnSpec::parse("f"))],
    };
    let (_, problems) = run("", &t, &moves);
    assert_eq!(
        problems
            .iter()
            .filter(|p| matches!(p, Problem::BadMove(_)))
            .count(),
        2
    );
    assert_eq!(problems.len(), 4, "{problems:?}");
}

#[test]
fn duplicates_pair_largest_with_largest() {
    // `#[cfg(unix)] fn spawn` and `#[cfg(windows)] fn spawn` in one file.
    let t = tree(vec![("p.rs", file(500, &[("spawn", 150), ("spawn", 110)]))]);
    let baseline = "fn | 120 | p.rs | spawn\nfn | 160 | p.rs | spawn\n";
    let (entries, problems) = run(baseline, &t, &Moves::default());
    assert_eq!(problems, []);
    assert_eq!(
        entries,
        base("fn | 110 | p.rs | spawn\nfn | 150 | p.rs | spawn\n")
    );
}

#[test]
fn the_text_round_trips() {
    let entries = base("file | 1200 | a b.rs\nfn | 130 | a b.rs | <W as From<&str>>::from\n");
    let text = format(&entries, "# header\n");
    assert_eq!(parse(&text).unwrap(), entries);
    assert!(parse("file\tx\ta.rs\n").is_err());
    assert!(parse("fn\t10\ta.rs\n").is_err());
}

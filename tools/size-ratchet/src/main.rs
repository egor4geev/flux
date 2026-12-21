//! The size ratchet of Flux (0.9.0, step 0): files over 1 000 lines and functions over 100 lines
//! are listed in `tools/size-ratchet/baseline.txt` and may only shrink; a new file or function over
//! the limit fails. The rules for agents — "Agent Development Guide" in the wiki.
//!
//! ```text
//! size-ratchet [check]          the tree against the baseline (CI's "Format" job)
//! size-ratchet update [--move-file OLD=NEW]... [--move-fn [PATH#]OLD=[PATH#]NEW]...
//!                               tightens the baseline to the tree; never takes growth or new items
//! size-ratchet init             the first baseline, only when there is none
//! ```
//!
//! The tree is every first-party `.rs` file git knows (tracked or new, not ignored) outside
//! `vendor/`. Lines are physical lines, comments and tests included; a function counts from its
//! signature to its closing brace. Files that hold only `const`/`static` tables (translations,
//! generated data) are under no file limit.

mod ratchet;
mod scan;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use ratchet::{Entry, FILE_LIMIT, FN_LIMIT, FnSpec, Kind, Moves, Problem, Tree};

const BASELINE: &str = "tools/size-ratchet/baseline.txt";
const RUN: &str = "cargo run --locked --manifest-path tools/size-ratchet/Cargo.toml --";
const GUIDE: &str = "\"Agent Development Guide\" in the wiki, «Куда класть новый код»";

const HEADER: &str = "\
# The size ratchet's baseline (tools/size-ratchet, 0.9.0 step 0). Generated: don't edit by hand.
# Files over 1000 lines and functions over 100 lines may stay or shrink, never grow.
#   check:  cargo run --locked --manifest-path tools/size-ratchet/Cargo.toml
#   update: cargo run --locked --manifest-path tools/size-ratchet/Cargo.toml -- update
# file<TAB>LINES<TAB>PATH | fn<TAB>LINES<TAB>PATH<TAB>NAME
";

enum Mode {
    Check,
    Update(Moves),
    Init,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("size-ratchet: {error}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let mode = parse_args(std::env::args().skip(1))?;
    let root = git(None, &["rev-parse", "--show-toplevel"])?;
    let root = PathBuf::from(root.trim());
    let tree = read_tree(&root)?;
    let baseline_path = root.join(BASELINE);
    let existing = std::fs::read_to_string(&baseline_path).ok();
    let baseline = match (&mode, &existing) {
        (Mode::Init, Some(_)) => return Err(format!("{BASELINE} exists: `update` tightens it")),
        (Mode::Init, None) => Vec::new(),
        (_, None) => return Err(format!("{BASELINE} is missing")),
        (_, Some(text)) => ratchet::parse(text).map_err(|e| format!("{BASELINE}: {e}"))?,
    };
    let moves = match &mode {
        Mode::Update(moves) => moves.clone(),
        _ => Moves::default(),
    };
    if matches!(mode, Mode::Init) {
        let entries = ratchet::snapshot(&tree);
        write(&baseline_path, &entries)?;
        println!("{BASELINE}: {} entries", entries.len());
        return Ok(ExitCode::SUCCESS);
    }
    let (entries, problems) = ratchet::reconcile(&baseline, &tree, &moves);
    if !problems.is_empty() {
        report(&problems);
        return Ok(ExitCode::FAILURE);
    }
    if let Mode::Update(_) = mode {
        let (tightened, dropped, added) = changes(&baseline, &entries);
        write(&baseline_path, &entries)?;
        println!("{BASELINE}: {tightened} tightened, {dropped} dropped, {added} moved in");
        return Ok(ExitCode::SUCCESS);
    }
    if entries != baseline {
        stale(&baseline, &entries);
        return Ok(ExitCode::FAILURE);
    }
    let files = entries.iter().filter(|e| e.kind == Kind::File).count();
    println!(
        "size-ratchet: {} files checked; baseline holds {files} files and {} functions",
        tree.len(),
        entries.len() - files
    );
    Ok(ExitCode::SUCCESS)
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Mode, String> {
    let mode = match args.next().as_deref() {
        None | Some("check") => return no_more(args, Mode::Check),
        Some("init") => return no_more(args, Mode::Init),
        Some("update") => Moves::default(),
        Some(other) => return Err(format!("unknown command `{other}`: check, update or init")),
    };
    let mut moves = mode;
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| format!("{flag} needs OLD=NEW"))?;
        let (old, new) = value
            .split_once('=')
            .ok_or_else(|| format!("{flag} needs OLD=NEW"))?;
        match flag.as_str() {
            "--move-file" => moves.files.push((old.into(), new.into())),
            "--move-fn" => moves.fns.push((FnSpec::parse(old), FnSpec::parse(new))),
            other => return Err(format!("unknown option `{other}`: --move-file, --move-fn")),
        }
    }
    Ok(Mode::Update(moves))
}

fn no_more(mut args: impl Iterator<Item = String>, mode: Mode) -> Result<Mode, String> {
    match args.next() {
        Some(extra) => Err(format!("unexpected `{extra}`")),
        None => Ok(mode),
    }
}

fn git(dir: Option<&Path>, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new("git");
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let output = command
        .args(args)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    String::from_utf8(output.stdout).map_err(|e| format!("git: {e}"))
}

fn read_tree(root: &Path) -> Result<Tree, String> {
    let listed = git(
        Some(root),
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
            "*.rs",
        ],
    )?;
    let mut tree = Tree::new();
    let mut unparsable = Vec::new();
    for path in listed
        .split('\0')
        .filter(|p| !p.is_empty() && !p.starts_with("vendor/"))
    {
        // Deleted, not yet staged.
        let Ok(source) = std::fs::read_to_string(root.join(path)) else {
            continue;
        };
        match scan::scan(&source) {
            Ok(scan) => {
                tree.insert(path.to_string(), scan);
            }
            Err(e) => {
                let at = e.span().start();
                unparsable.push(format!("{path}:{}:{}: {e}", at.line, at.column + 1));
            }
        }
    }
    if unparsable.is_empty() {
        Ok(tree)
    } else {
        Err(format!("can't parse:\n  {}", unparsable.join("\n  ")))
    }
}

fn write(path: &Path, entries: &[Entry]) -> Result<(), String> {
    std::fs::write(path, ratchet::format(entries, HEADER)).map_err(|e| format!("{BASELINE}: {e}"))
}

fn report(problems: &[Problem]) {
    let github = std::env::var_os("GITHUB_ACTIONS").is_some();
    for problem in problems {
        let (at, message) = describe(problem);
        eprintln!("{at}: {message}");
        if github {
            let (file, line) = at.split_once(':').unwrap_or((&at, "1"));
            println!("::error file={file},line={line},title=Size ratchet::{message}");
        }
    }
    eprintln!(
        "\n{} problem(s). Files over {FILE_LIMIT} lines and functions over {FN_LIMIT} lines may only \
         shrink; new ones may not appear. Split the code by responsibility — {GUIDE}.\n\
         Moved or renamed a baselined file or function? Record it (its allowance moves with it):\n  \
         {RUN} update --move-file OLD_PATH=NEW_PATH\n  {RUN} update --move-fn [PATH#]OLD_NAME=[PATH#]NEW_NAME",
        problems.len()
    );
}

fn describe(problem: &Problem) -> (String, String) {
    match problem {
        Problem::NewFile { path, lines } => (
            path.clone(),
            format!("new file of {lines} lines, over the {FILE_LIMIT}-line limit: split it"),
        ),
        Problem::GrownFile {
            path,
            lines,
            allowed,
        } => (
            path.clone(),
            format!(
                "{lines} lines, its baseline allows {allowed}: this file may only shrink — put the \
                 new code in a module of its own"
            ),
        ),
        Problem::NewFn {
            path,
            name,
            line,
            lines,
        } => (
            format!("{path}:{line}"),
            format!("fn {name} is {lines} lines, over the {FN_LIMIT}-line limit: split it"),
        ),
        Problem::GrownFn {
            path,
            name,
            line,
            lines,
            allowed,
        } => (
            format!("{path}:{line}"),
            format!(
                "fn {name} is {lines} lines, its baseline allows {allowed}: it may only shrink — \
                 move the new part into a function of its own"
            ),
        ),
        Problem::BadMove(text) => ("move".into(), text.clone()),
    }
}

/// (tightened, dropped, added) between two baselines.
fn changes(old: &[Entry], new: &[Entry]) -> (usize, usize, usize) {
    let key = |e: &Entry| (e.kind, e.path.clone(), e.name.clone());
    let old_keys: Vec<_> = old.iter().map(key).collect();
    let new_keys: Vec<_> = new.iter().map(key).collect();
    let tightened = new
        .iter()
        .filter(|e| old.iter().any(|o| key(o) == key(e) && o.lines != e.lines));
    let dropped = old_keys.iter().filter(|k| !new_keys.contains(k)).count();
    let added = new_keys.iter().filter(|k| !old_keys.contains(k)).count();
    (tightened.count(), dropped, added)
}

fn stale(old: &[Entry], new: &[Entry]) {
    let shown = |e: &Entry| match e.kind {
        Kind::File => format!("file {} ({} lines)", e.path, e.lines),
        Kind::Fn => format!("fn {} in {} ({} lines)", e.name, e.path, e.lines),
    };
    for e in old.iter().filter(|e| !new.contains(e)) {
        eprintln!("- {}", shown(e));
    }
    for e in new.iter().filter(|e| !old.contains(e)) {
        eprintln!("+ {}", shown(e));
    }
    eprintln!(
        "\n{BASELINE} is looser than the code (it shrank, moved or went under the limits). \
         Tighten it and commit the result:\n  {RUN} update"
    );
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        println!("::error file={BASELINE},title=Size ratchet::Stale baseline: run `{RUN} update`");
    }
}

//! The domain check of Flux (0.9.0, «Устройство внутри доменов»): three rules of AGENTS.md.
//! - The code of a domain or crate lives in a layer: `api`, `actions.rs`, `model/`, `ui/`,
//!   `services/`, declared by the index (`git.rs`, `lib.rs`).
//! - Types live apart from code: one type per file in a topic's `structs/`, `enums/`, `traits/`,
//!   their code in its `implementations/`; an index holds only `mod` and `use`.
//! - The app's domains depend one way: base → terminal → editor (with media) → git → agents →
//!   plugins → flows → the top.
//!
//! A flat domain (`workspace`, the author's decision) has no layers: its index and the files directly
//! in its folder are the window's zones and hold code, `impl` blocks included; its types live one per
//! file in its `structs/`, `enums/`, `traits/` or in a zone's topic folder (`islands/`, `tabs/`).
//!
//! What doesn't follow them yet is listed in `tools/domain-check/baseline.txt`, and the list may only
//! shrink: a new file outside the rules or a new reference against the order fails.
//!
//! ```text
//! domain-check [check]      the tree against the baseline (CI's "Format" job)
//! domain-check update [--move-file OLD=NEW]... [--rename OLD=NEW]...
//!                           drops what the code no longer needs; never takes new entries
//! domain-check init         the first baseline, only when there is none
//! ```
//!
//! The tree is every `.rs` file git knows (tracked or new, not ignored) in `flux-app/src/` and
//! `crates/*/src/`, except the app's `main.rs`, the crates' binaries and the plugins' SDK
//! (`flux-plugin-api`: its modules are the public paths plugins are built against); the
//! translations (`i18n/`) are checked only for the order. Test code (`#[cfg(test)]`) is free of
//! the layout rules, not of the order.

mod baseline;
mod layout;
mod refs;
mod rules;

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use baseline::{Entry, Moves};
use layout::Finding;
use rules::{Located, Place};

const BASELINE: &str = "tools/domain-check/baseline.txt";
const RUN: &str = "cargo run --locked --manifest-path tools/domain-check/Cargo.toml --";
const GUIDE: &str = "AGENTS.md and \"Agent Development Guide\" in the wiki, «Устройство домена»";

const HEADER: &str = "\
# The domain check's baseline (tools/domain-check, 0.9.0). Generated: don't edit by hand.
# What doesn't follow the rules yet; entries may only go away.
#   check:  cargo run --locked --manifest-path tools/domain-check/Cargo.toml
#   update: cargo run --locked --manifest-path tools/domain-check/Cargo.toml -- update
# layout<TAB>PATH — a file not yet in the layer structure
# up<TAB>FROM<TAB>TO<TAB>ITEM — domain FROM uses ITEM of domain TO, which is above it
";

enum Mode {
    Check,
    Update(Moves),
    Init,
}

/// One broken rule: the entry that would allow it, where, and what is wrong.
struct Violation {
    entry: Entry,
    at: String,
    message: String,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("domain-check: {error}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let mode = parse_args(std::env::args().skip(1))?;
    let root = PathBuf::from(git(None, &["rev-parse", "--show-toplevel"])?.trim());
    let (violations, checked) = scan(&root)?;
    let current: BTreeSet<Entry> = violations.iter().map(|v| v.entry.clone()).collect();
    let baseline_path = root.join(BASELINE);
    let existing = std::fs::read_to_string(&baseline_path).ok();
    if let Mode::Init = mode {
        if existing.is_some() {
            return Err(format!("{BASELINE} exists: `update` tightens it"));
        }
        write(&baseline_path, &current)?;
        println!("{BASELINE}: {} entries", current.len());
        return Ok(ExitCode::SUCCESS);
    }
    let text = existing.ok_or_else(|| format!("{BASELINE} is missing"))?;
    let parsed = baseline::parse(&text).map_err(|e| format!("{BASELINE}: {e}"))?;
    let moves = match &mode {
        Mode::Update(moves) => moves.clone(),
        _ => Moves::default(),
    };
    let allowed = baseline::apply(&parsed, &moves)?;
    let new: Vec<&Violation> = violations
        .iter()
        .filter(|v| !allowed.contains(&v.entry))
        .collect();
    if !new.is_empty() {
        report(&new);
        return Ok(ExitCode::FAILURE);
    }
    if let Mode::Update(_) = mode {
        write(&baseline_path, &current)?;
        println!(
            "{BASELINE}: {} entries dropped, {} left",
            allowed.len() - current.len(),
            current.len()
        );
        return Ok(ExitCode::SUCCESS);
    }
    if current != allowed {
        stale(&allowed, &current);
        return Ok(ExitCode::FAILURE);
    }
    let files = current
        .iter()
        .filter(|e| matches!(e, Entry::Layout(_)))
        .count();
    println!(
        "domain-check: {checked} files checked; baseline holds {files} files outside the layers and \
         {} references against the order",
        current.len() - files
    );
    Ok(ExitCode::SUCCESS)
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Mode, String> {
    match args.next().as_deref() {
        None | Some("check") => return no_more(args, Mode::Check),
        Some("init") => return no_more(args, Mode::Init),
        Some("update") => {}
        Some(other) => return Err(format!("unknown command `{other}`: check, update or init")),
    }
    let mut moves = Moves::default();
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| format!("{flag} needs OLD=NEW"))?;
        let (old, new) = value
            .split_once('=')
            .ok_or_else(|| format!("{flag} needs OLD=NEW"))?;
        match flag.as_str() {
            "--move-file" => moves.files.push((old.into(), new.into())),
            "--rename" => moves.items.push((old.into(), new.into())),
            other => return Err(format!("unknown option `{other}`: --move-file, --rename")),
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

/// Every broken rule in the tree, and how many files were read.
fn scan(root: &Path) -> Result<(Vec<Violation>, usize), String> {
    let listed = git(
        Some(root),
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
            "crates/*.rs",
            "flux-app/*.rs",
        ],
    )?;
    let mut files: Vec<(String, Located, syn::File)> = Vec::new();
    let mut unparsable = Vec::new();
    for path in listed.split('\0').filter(|p| !p.is_empty()) {
        let Some(located) = rules::locate(path)? else {
            continue;
        };
        // Deleted, not yet staged.
        let Ok(source) = std::fs::read_to_string(root.join(path)) else {
            continue;
        };
        match syn::parse_file(&source) {
            Ok(file) => files.push((path.to_string(), located, file)),
            Err(e) => {
                let at = e.span().start();
                unparsable.push(format!("{path}:{}:{}: {e}", at.line, at.column + 1));
            }
        }
    }
    if !unparsable.is_empty() {
        return Err(format!("can't parse:\n  {}", unparsable.join("\n  ")));
    }
    // (unit, path below it) of the files inside a unit; empty for the others.
    let inside: Vec<(String, Vec<String>)> = files
        .iter()
        .map(|(_, located, _)| match &located.place {
            Place::Inside(parts) => (located.unit.clone(), parts.clone()),
            _ => (located.unit.clone(), Vec::new()),
        })
        .collect();
    let folders: HashSet<(String, Vec<String>)> = inside
        .iter()
        .flat_map(|(unit, parts)| {
            (1..parts.len()).map(move |depth| (unit.clone(), parts[..depth].to_vec()))
        })
        .collect();
    let strays = layout::strays(&inside);
    let mut violations = Vec::new();
    for (index, (path, located, file)) in files.iter().enumerate() {
        let (unit, parts) = &inside[index];
        let mut stem = parts.clone();
        if let Some(last) = stem.last_mut() {
            *last = last.trim_end_matches(".rs").to_string();
        }
        let is_index = !stem.is_empty() && folders.contains(&(unit.clone(), stem));
        let mut findings = layout::check_file(located, is_index, file);
        if strays.contains(&index) {
            findings.push(Finding {
                line: 1,
                message: "a topic's folder holds only structs/, enums/, traits/ and \
                          implementations/; its index sits next to it"
                    .into(),
            });
        }
        violations.extend(findings.into_iter().map(|finding| Violation {
            entry: Entry::Layout(path.clone()),
            at: format!("{path}:{}", finding.line),
            message: finding.message,
        }));
        violations.extend(against_the_order(path, located, file));
    }
    Ok((violations, files.len()))
}

fn against_the_order(path: &str, located: &Located, file: &syn::File) -> Vec<Violation> {
    let Some(from) = &located.domain else {
        return Vec::new();
    };
    let Some(from_level) = rules::level(from) else {
        return Vec::new();
    };
    refs::references(file)
        .into_iter()
        .filter(|r| rules::level(&r.domain).is_some_and(|to| to > from_level))
        .map(|r| Violation {
            entry: Entry::Up {
                from: from.clone(),
                to: r.domain.clone(),
                item: r.item.clone(),
            },
            at: format!("{path}:{}", r.line),
            message: format!(
                "`{}`: {from} uses {}, which is above it in the order of domains",
                r.path, r.domain
            ),
        })
        .collect()
}

fn write(path: &Path, entries: &BTreeSet<Entry>) -> Result<(), String> {
    std::fs::write(path, baseline::format(entries, HEADER)).map_err(|e| format!("{BASELINE}: {e}"))
}

fn report(violations: &[&Violation]) {
    let github = std::env::var_os("GITHUB_ACTIONS").is_some();
    for violation in violations {
        eprintln!("{}: {}", violation.at, violation.message);
        if github {
            let (file, line) = violation.at.split_once(':').unwrap_or((&violation.at, "1"));
            println!(
                "::error file={file},line={line},title=Domain check::{}",
                violation.message
            );
        }
    }
    eprintln!(
        "\n{} problem(s). New code follows the layers, keeps its types apart from its code and \
         depends only on the domains below — {GUIDE}. To reach a domain above, put an action or a \
         registry in base/ with the handler in the owner, or emit an event the top subscribes to.\n\
         Moved a listed file or folder, or renamed an item used against the order? Record it (its \
         entries move with it):\n  {RUN} update --move-file OLD_PATH=NEW_PATH\n  \
         {RUN} update --rename OLD_NAME=NEW_NAME",
        violations.len()
    );
}

fn stale(old: &BTreeSet<Entry>, new: &BTreeSet<Entry>) {
    for entry in old.difference(new) {
        match entry {
            Entry::Layout(path) => eprintln!("- {path} follows the layout rules now"),
            Entry::Up { from, to, item } => eprintln!("- {from} no longer uses {item} of {to}"),
        }
    }
    eprintln!(
        "\n{BASELINE} is looser than the code. Tighten it and commit the result:\n  {RUN} update"
    );
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        println!("::error file={BASELINE},title=Domain check::Stale baseline: run `{RUN} update`");
    }
}

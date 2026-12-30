//! C and C++: `int main(…)`, when the project says how to build it.

use std::path::Path;

use super::marking::marks;
use crate::RunKind;
use crate::api::{FileTargets, RunLanguage, TargetKind};
use crate::model::manifests::{
    MAKEFILES, folders, is_phony, make_kind, make_rules, read, relative,
};
use crate::model::source::{Source, Syntax};
use crate::model::targets::{Command, Found};

pub(super) const EXTENSIONS: &[&str] = &["c", "cc", "cpp", "cxx", "c++"];

const LISTS: &str = "CMakeLists.txt";

pub(super) fn targets(root: &Path, path: &Path, file: &str, text: &str) -> Option<FileTargets> {
    if !text.contains("main") {
        return None;
    }
    let found = find(&Source::read(text, Syntax::C))?;
    let command = folders(root, path)
        .find_map(|folder| cmake(root, folder, path).or_else(|| make(root, folder, path)))?;
    Some(marks(file, file, Vec::new(), vec![found], |_| {
        Some(command.clone())
    }))
}

fn find(source: &Source<'_>) -> Option<Found> {
    let mut at = 0;
    while at < source.len() {
        let is_main = source.is_word(at, "main")
            && source.is_sign(at + 1, b'(')
            && at > 0
            && matches!(source.word(at - 1), Some("int" | "auto" | "void"));
        if is_main {
            let after = source.close(at + 1) + 1;
            // `-> int`, `noexcept`.
            let body = (after..after + 6).find(|token| source.is_sign(*token, b'{'));
            let ends = (after..after + 6).find(|token| source.is_sign(*token, b';'));
            if let Some(body) = body.filter(|body| ends.is_none_or(|end| end > *body)) {
                let mut found = Found::new(TargetKind::Main, "main", source.line(at));
                found.end = source.line(source.close(body));
                return Some(found);
            }
        }
        // `extern "C" {` holds the same code as around it.
        let is_plain = at >= 2 && source.is_text(at - 1) && source.is_word(at - 2, "extern");
        at = match source.opens(at) && !is_plain {
            true => source.close(at) + 1,
            false => at + 1,
        };
    }
    None
}

/// Builds the target of the `Makefile` the file goes into and runs it; or asks `make run`.
fn make(root: &Path, folder: &Path, path: &Path) -> Option<Command> {
    let text = MAKEFILES.iter().find_map(|name| read(folder, name))?;
    let rules = make_rules(&text);
    let file = relative(folder, path)?;
    let stem = file
        .rsplit_once('.')
        .map_or(file.as_str(), |(stem, _)| stem);
    let object = format!("{}.o", stem.rsplit('/').next().unwrap_or(stem));
    let is_made_of = |needs: &[String]| {
        needs.iter().any(|need| {
            need.trim_start_matches("./") == file || need.rsplit('/').next() == Some(&object)
        })
    };
    let folder = relative(root, folder)?;
    let command = |program: String, args: Vec<String>, before| Command {
        language: RunLanguage::Cpp,
        folder: folder.clone(),
        program,
        args,
        before,
    };
    let made = rules.iter().find(|rule| {
        !rule.name.ends_with(".o") && !is_phony(&text, &rule.name) && is_made_of(&rule.needs)
    });
    if let Some(rule) = made.filter(|rule| make_kind(&rule.name) == RunKind::Script) {
        let program = format!("./{}{}", rule.name, std::env::consts::EXE_SUFFIX);
        return Some(command(
            program,
            vec![],
            Some(format!("make {}", rule.name)),
        ));
    }
    let run = rules
        .iter()
        .find(|rule| make_kind(&rule.name) == RunKind::App)?;
    Some(command("make".into(), vec![run.name.clone()], None))
}

/// Builds the program of `CMakeLists.txt` in `folder` the file goes into, in `build` of the whole
/// CMake project, and runs it.
fn cmake(root: &Path, folder: &Path, path: &Path) -> Option<Command> {
    let calls = cmake_calls(&read(folder, LISTS)?);
    let lists = folder.join(LISTS);
    let (top, top_calls) = folders(root, &lists)
        .filter_map(|folder| Some((folder, cmake_calls(&read(folder, LISTS)?))))
        .filter(|(_, calls)| calls.iter().any(|(name, _)| name == "project"))
        .last()?;
    let file = relative(folder, path)?;
    let mut name = executable(&calls, &file)?.clone();
    if name.contains('$') {
        let project = |calls: &[(String, Vec<String>)]| {
            let project = calls.iter().find(|(name, _)| name == "project")?;
            project.1.first().cloned()
        };
        let project = project(&calls).or_else(|| project(&top_calls))?;
        name = name
            .replace("${PROJECT_NAME}", &project)
            .replace("${CMAKE_PROJECT_NAME}", &project);
    }
    // It goes into a shell.
    let is_safe = |char: char| char.is_ascii_alphanumeric() || "_.+-".contains(char);
    if name.is_empty() || name.starts_with('-') || !name.chars().all(is_safe) {
        return None;
    }
    let is_top = folder == top;
    let mut way = match output_folder(&calls, is_top)? {
        Some(way) => way,
        None => match output_folder(&top_calls, true)? {
            Some(way) => way,
            None => vec!["build".to_string(), relative(top, folder)?],
        },
    };
    let cache = read(&top.join("build"), "CMakeCache.txt");
    // Visual Studio keeps every configuration in a folder of its own.
    let is_flat = cache.as_ref().is_some_and(|cache| {
        cache.contains("GENERATOR:INTERNAL=Ninja") || cache.contains("Makefiles")
    });
    if cfg!(windows) && !is_flat {
        way.push("Debug".to_string());
    }
    way.push(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    way.retain(|name| !name.is_empty());
    let build = format!("cmake --build build --target {name}");
    let before = match cache {
        Some(_) => build,
        None if cfg!(windows) => format!("cmd /d /c cmake -S . -B build && {build}"),
        None => format!("sh -c 'cmake -S . -B build && {build}'"),
    };
    Some(Command {
        language: RunLanguage::Cpp,
        folder: relative(root, top)?,
        program: match way.as_slice() {
            // Not a name to be found in `PATH`.
            [name] => format!("./{name}"),
            _ => way.join("/"),
        },
        args: Vec::new(),
        before: Some(before),
    })
}

/// Where the file has its programs put, from the folder of the whole CMake project: `Some(None)` —
/// it doesn't say; none — in a way only CMake reads. `is_top`: the file is the project's own.
fn output_folder(calls: &[(String, Vec<String>)], is_top: bool) -> Option<Option<Vec<String>>> {
    let mut outputs = calls.iter().filter_map(|(call, args)| {
        let name = args.first()?;
        (call == "set" && name == "CMAKE_RUNTIME_OUTPUT_DIRECTORY").then_some(args)
    });
    let Some(output) = outputs.next() else {
        return Some(None);
    };
    // Which of several holds depends on conditions.
    if outputs.next().is_some() {
        return None;
    }
    let output = output.get(1)?;
    let (base, inside) = output.strip_prefix("${")?.split_once('}')?;
    // A project inside of the project has folders of its own.
    let has_own_project = !is_top && calls.iter().any(|(call, _)| call == "project");
    let base = match base {
        "CMAKE_BINARY_DIR" => "build",
        "CMAKE_SOURCE_DIR" => "",
        "PROJECT_BINARY_DIR" if !has_own_project => "build",
        "PROJECT_SOURCE_DIR" if !has_own_project => "",
        _ => return None,
    };
    let is_plain = |char: char| char.is_ascii_alphanumeric() || "_.+-/".contains(char);
    if !(inside.is_empty() || inside.starts_with('/'))
        || inside.contains("..")
        || !inside.chars().all(is_plain)
    {
        return None;
    }
    Some(Some(vec![
        base.to_string(),
        inside.trim_matches('/').to_string(),
    ]))
}

/// The program `file` goes into. When its sources are listed in a way only CMake reads, the only
/// program there is.
fn executable<'a>(calls: &'a [(String, Vec<String>)], file: &str) -> Option<&'a String> {
    let sources = |args: &[String]| -> Vec<String> {
        args.iter()
            .skip(1)
            .flat_map(|source| {
                let variable = source
                    .strip_prefix("${")
                    .and_then(|name| name.strip_suffix('}'));
                let set = calls.iter().find(|(name, args)| {
                    name == "set"
                        && variable.is_some()
                        && args.first().map(String::as_str) == variable
                });
                match set {
                    Some((_, args)) => args[1..].to_vec(),
                    None => vec![source.clone()],
                }
            })
            .collect()
    };
    let programs: Vec<&Vec<String>> = calls
        .iter()
        .filter(|(name, args)| name == "add_executable" && !args.is_empty())
        .map(|(_, args)| args)
        .collect();
    let owner = programs.iter().find(|args| {
        sources(args).iter().any(|source| {
            let source = source
                .trim_start_matches("${CMAKE_CURRENT_SOURCE_DIR}/")
                .trim_start_matches("${PROJECT_SOURCE_DIR}/")
                .trim_start_matches("./");
            source == file
        })
    });
    let only = match programs.as_slice() {
        [only] if sources(only).iter().any(|source| source.starts_with("${")) => Some(only),
        _ => None,
    };
    owner.or(only)?.first()
}

/// The commands of a `CMakeLists.txt` with their arguments.
fn cmake_calls(text: &str) -> Vec<(String, Vec<String>)> {
    let code: Vec<&str> = text
        .lines()
        .map(|line| line.split('#').next().unwrap_or_default())
        .collect();
    let code = code.join("\n");
    code.split(')')
        .filter_map(|call| {
            let (name, args) = call.split_once('(')?;
            let args = args
                .split_whitespace()
                .map(|arg| arg.trim_matches('"').to_string())
                .collect();
            Some((name.trim().to_ascii_lowercase(), args))
        })
        .collect()
}

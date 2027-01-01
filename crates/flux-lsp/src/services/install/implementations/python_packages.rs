//! Packages of PyPI: which version a Python runs, and its wheel.

use std::process::Command;

use flux_platform::process::Background;
use serde_json::{Value, json};

use crate::services::install::{Installer, NEEDS_PYTHON, find_tool, tool_homes};

/// The version of a Python: 3.12.4.
pub type PythonVersion = [u32; 3];

/// The release and its number after it: `1.8.21` and `1.8.21.post1`.
type Version = (Vec<u32>, u32);

impl Installer<'_> {
    /// The newest wheel without compiled parts that `python` runs. The newest one there is goes into
    /// `<dir>/<name>`, an older one, for an old Python, into a folder of its own next to it.
    pub(in crate::services::install) fn python_package(
        &self,
        name: &str,
        package: &str,
        entry: &str,
        key: &str,
        python: Option<PythonVersion>,
    ) -> Result<(), String> {
        let python = match python {
            Some(python) => python,
            None => self.machines_python()?,
        };
        self.report(format!("Looking up the latest {name}"), None);
        let answer = self.fetch(&format!("{}/{package}/json", self.sources.pypi))?;
        let answer: Value = serde_json::from_str(&answer)
            .map_err(|err| format!("Unexpected answer from PyPI: {err}"))?;
        let [major, minor, _] = python;
        let found = newest_wheel(&answer, Some(python))
            .ok_or_else(|| format!("No {package} for Python {major}.{minor}"))?;
        let (version, wheel) = found;
        let newest = newest_wheel(&answer, None).is_some_and(|(newest, _)| newest == version);
        let folder = match newest {
            true => name.to_string(),
            false => format!("{name}-{version}"),
        };
        let text = |value: &Value| value.as_str().map(str::to_string);
        let sha256 = text(&wheel["digests"]["sha256"]);
        let manifest = json!({
            "recipe": key,
            "version": version,
            "asset": wheel["filename"],
            "sha256": sha256,
            "requires_python": wheel["requires_python"],
            "python": format!("{major}.{minor}"),
        });
        let url = text(&wheel["url"]).ok_or("Unexpected answer from PyPI")?;
        let archive = (url.as_str(), wheel["size"].as_u64(), sha256.as_deref());
        self.whole(name, &folder, archive, entry, manifest)
    }

    /// The version of the Python in the servers' search path.
    fn machines_python(&self) -> Result<PythonVersion, String> {
        let python = find_python().ok_or(NEEDS_PYTHON)?;
        let mut command = Command::new(python);
        command
            .background()
            .args(["-I", "-c", "import sys; print(*sys.version_info[:3])"]);
        let said = self.run(&mut command, "Python")?.text();
        let numbers: Vec<u32> = said.split_whitespace().flat_map(str::parse).collect();
        numbers.try_into().map_err(|_| NEEDS_PYTHON.to_string())
    }
}

pub(in crate::services::install) fn find_python() -> Option<std::path::PathBuf> {
    ["python3", "python"].into_iter().find_map(find_tool)
}

/// Where a package installed by this recipe is: for `python`, or for any.
pub(in crate::services::install) fn package_home(
    dir: &std::path::Path,
    name: &str,
    key: &str,
    python: Option<PythonVersion>,
) -> Option<std::path::PathBuf> {
    let fits = |manifest: &Value, own_folder: bool| {
        let Some(python) = python else {
            return true;
        };
        let runs = runs_on(manifest["requires_python"].as_str(), python);
        // An older version is the newest one only for the Python it was looked up for, and for
        // those before it.
        let looked_up_for = manifest["python"].as_str().and_then(version);
        runs && (own_folder
            || looked_up_for.is_some_and(|(asked, _)| python[..2].to_vec() <= asked))
    };
    tool_homes(dir, name)
        .into_iter()
        .filter_map(|(home, manifest)| {
            let own_folder = home.file_name().is_some_and(|folder| folder == name);
            let same = manifest["recipe"].as_str() == Some(key);
            let version = manifest["version"].as_str().and_then(version)?;
            (same && fits(&manifest, own_folder)).then_some((version, home))
        })
        .max()
        .map(|(_, home)| home)
}

/// The newest version with such a wheel that isn't withdrawn or a preview, and runs on `python`.
pub(in crate::services::install) fn newest_wheel(
    answer: &Value,
    python: Option<PythonVersion>,
) -> Option<(&str, &Value)> {
    let releases = answer["releases"].as_object()?;
    let wheels = releases.iter().filter_map(|(text, files)| {
        let number = version(text)?;
        let wheel = files.as_array()?.iter().find(|file| {
            let name = file["filename"].as_str().unwrap_or_default();
            let runs = |python| runs_on(file["requires_python"].as_str(), python);
            name.ends_with("-none-any.whl")
                && file["yanked"].as_bool() != Some(true)
                && python.is_none_or(runs)
        })?;
        Some((number, (text.as_str(), wheel)))
    });
    let newest = wheels.max_by(|(one, _), (other, _)| one.cmp(other));
    newest.map(|(_, found)| found)
}

/// None for a preview: `2.0.0a1`, `1.0rc2`, `1.0.dev3`.
fn version(text: &str) -> Option<Version> {
    let (release, post) = match text.split_once(".post") {
        Some((release, post)) => (release, post.parse::<u32>().ok()?.saturating_add(1)),
        None => (text, 0),
    };
    let mut release: Vec<u32> = (release.trim_start_matches('v').split('.'))
        .map(|number| number.parse().ok())
        .collect::<Option<_>>()?;
    while release.last() == Some(&0) {
        release.pop();
    }
    Some((release, post))
}

/// Whether `python` is among those a package asks for: `>=3.8, !=3.9.7, <4`. What can't be read
/// isn't taken for a yes.
pub(in crate::services::install) fn runs_on(requires: Option<&str>, python: PythonVersion) -> bool {
    let conditions = requires.unwrap_or_default().split(',').map(str::trim);
    let mut conditions = conditions.filter(|condition| !condition.is_empty());
    conditions.all(|condition| meets(condition, python).unwrap_or(false))
}

fn meets(condition: &str, python: PythonVersion) -> Option<bool> {
    let end = condition.find(|c: char| c.is_ascii_digit())?;
    let (sign, number) = (condition[..end].trim(), condition[end..].trim());
    let (number, any_after) = match number.strip_suffix(".*") {
        Some(number) => (number, true),
        None => (number, false),
    };
    let asked: Vec<u32> =
        (number.split('.').map(|part| part.parse().ok())).collect::<Option<_>>()?;
    let part = |at: usize| asked.get(at).copied().unwrap_or(0);
    let whole: PythonVersion = [part(0), part(1), part(2)];
    let starts = |count: usize| (0..count.min(3)).all(|at| python[at] == part(at));
    let same = match any_after {
        true => starts(asked.len()),
        false => python == whole,
    };
    Some(match sign {
        ">=" => python >= whole,
        ">" => python > whole,
        "<=" => python <= whole,
        "<" => python < whole,
        "==" | "===" => same,
        "!=" => !same,
        "~=" => python >= whole && asked.len() > 1 && starts(asked.len() - 1),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_python_is_what_the_package_asks_for_or_isnt() {
        for (requires, python, runs) in [
            (None, [2, 7, 18], true),
            (Some(""), [3, 9, 6], true),
            (Some(">=3.8"), [3, 9, 6], true),
            (Some(">=3.10"), [3, 9, 6], false),
            (Some(">=3.8, <4"), [3, 14, 0], true),
            (Some(">=3.8,!=3.9.*"), [3, 9, 6], false),
            (Some(">=3.8,!=3.9.7"), [3, 9, 6], true),
            (Some("~=3.8"), [3, 12, 1], true),
            (Some("~=3.8.1"), [3, 9, 0], false),
            (Some("==3.12.*"), [3, 12, 1], true),
            (Some("==3.12"), [3, 12, 1], false),
            (Some("> 2.7"), [3, 8, 0], true),
            (Some("<=3.11.2"), [3, 11, 3], false),
            (Some("some day"), [3, 12, 0], false),
        ] {
            assert_eq!(runs_on(requires, python), runs, "{requires:?} {python:?}");
        }
    }

    #[test]
    fn versions_are_numbers_and_previews_are_none() {
        assert!(version("1.8.9") < version("1.8.21"));
        assert!(version("1.8.21") < version("1.8.21.post1"));
        assert_eq!(version("1.8.0"), version("1.8"));
        for preview in ["2.0.0a1", "1.0rc1", "1.0.dev3", "", "x"] {
            assert_eq!(version(preview), None, "{preview}");
        }
    }

    #[test]
    fn the_newest_wheel_is_the_newest_this_python_runs() {
        let file = |name: &str, requires: &str, yanked: bool| json!({ "filename": name, "requires_python": requires, "yanked": yanked });
        let answer = json!({ "releases": {
            "1.8.9": [file("x-1.8.9-py3-none-any.whl", ">=3.8", false)],
            "1.8.21": [
                file("x-1.8.21.tar.gz", ">=3.8", false),
                file("x-1.8.21-cp312-cp312-macosx_11_0_arm64.whl", ">=3.8", false),
                file("x-1.8.21-py2.py3-none-any.whl", ">=3.8", false),
            ],
            "1.8.23": [file("x-1.8.23-py3-none-any.whl", ">=3.10", false)],
            "1.8.24": [file("x-1.8.24-py3-none-any.whl", ">=3.10", true)],
            "1.8.25": [file("x-1.8.25-cp312-cp312-win_amd64.whl", ">=3.10", false)],
            "2.0.0a2": [file("x-2.0.0a2-py3-none-any.whl", ">=3.10", false)],
        }});
        let newest = |python| newest_wheel(&answer, python).map(|(version, _)| version);
        assert_eq!(newest(None), Some("1.8.23"));
        assert_eq!(newest(Some([3, 12, 1])), Some("1.8.23"));
        assert_eq!(newest(Some([3, 9, 6])), Some("1.8.21"));
        assert_eq!(newest(Some([3, 7, 0])), None);
        assert_eq!(newest_wheel(&json!({ "message": "Not Found" }), None), None);
    }
}

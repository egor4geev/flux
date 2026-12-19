use std::path::{Path, PathBuf};
use std::process::Command;

use crate::services::install::bundle::{Prepared, current_bundle};
use crate::services::install::folder;

/// Unpacks and checks a downloaded archive (see the module). Blocks.
pub fn prepare(archive: &Path, version: &crate::Version) -> Result<Prepared, String> {
    if cfg!(windows) {
        return folder::prepare(archive, version);
    }
    let requirement = match current_bundle() {
        Some(bundle) => Some(designated_requirement(&bundle)?),
        None => None,
    };
    prepare_with_requirement(archive, version, requirement.as_deref())
}

/// [`prepare`] with the designated requirement the new bundle must satisfy (`None` — any valid
/// signature: Flux isn't running from a bundle). [`Prepared::target`] is the running bundle, or
/// `/Applications/Flux.app` when there is none.
pub fn prepare_with_requirement(
    archive: &Path,
    version: &crate::Version,
    requirement: Option<&str>,
) -> Result<Prepared, String> {
    let dir = archive
        .parent()
        .ok_or_else(|| format!("{}: no folder", archive.display()))?
        .join("unpacked");
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    }
    std::fs::create_dir_all(&dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    run(Command::new("/usr/bin/ditto")
        .arg("-x")
        .arg("-k")
        .arg(archive)
        .arg(&dir))
    .map_err(|err| format!("The update couldn't be unpacked: {err}"))?;

    let apps: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|err| format!("{}: {err}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "app") && path.is_dir())
        .collect();
    let [app] = apps.as_slice() else {
        return Err(format!(
            "The update holds {} applications instead of one Flux.app",
            apps.len()
        ));
    };

    let plist = app.join("Contents/Info.plist");
    let shown = run(Command::new("/usr/libexec/PlistBuddy")
        .arg("-c")
        .arg("Print :CFBundleShortVersionString")
        .arg(&plist))
    .map_err(|err| format!("The update's version can't be read: {err}"))?;
    let shown = shown.trim();
    if crate::Version::parse(shown).ok().as_ref() != Some(version) {
        return Err(format!(
            "The update is Flux {shown}, the release says {version}: it wasn't installed"
        ));
    }

    run(Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app))
    .map_err(|err| format!("The update's code signature isn't valid: {err}"))?;
    if let Some(requirement) = requirement {
        run(Command::new("/usr/bin/codesign")
            .arg("--verify")
            .arg("--test-requirement")
            .arg(format!("={requirement}"))
            .arg(app))
        .map_err(|err| {
            format!(
                "The update isn't signed by the same certificate as this Flux: it wasn't \
                 installed ({err})"
            )
        })?;
    }

    Ok(Prepared {
        app: app.clone(),
        target: current_bundle().unwrap_or_else(|| PathBuf::from("/Applications/Flux.app")),
        version: version.clone(),
    })
}

/// The designated requirement of a signed bundle (`codesign -d -r-`): `identifier "…" and
/// certificate root = H"…"` for Flux's certificate, `cdhash H"…"` for an ad-hoc signature.
pub fn designated_requirement(bundle: &Path) -> Result<String, String> {
    let output = Command::new("/usr/bin/codesign")
        .args(["-d", "-r-"])
        .arg(bundle)
        .output()
        .map_err(|err| format!("codesign: {err}"))?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    text.lines()
        .find_map(|line| {
            // An implicit requirement (codesign made it, the signature has none) is printed as a
            // comment: `# designated => …`.
            let line = line.trim();
            let line = line.strip_prefix('#').map(str::trim_start).unwrap_or(line);
            line.strip_prefix("designated => ")
        })
        .map(|requirement| requirement.trim().to_string())
        .ok_or_else(|| {
            format!(
                "This Flux's code signature has no designated requirement ({}): {}",
                bundle.display(),
                text.trim()
            )
        })
}

/// Runs a command; its stdout, or its stderr as the error.
pub(in crate::services::install) fn run(command: &mut Command) -> Result<String, String> {
    let output = command.output().map_err(|err| err.to_string())?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(if stderr.trim().is_empty() {
            output.status.to_string()
        } else {
            stderr.trim().to_string()
        })
    }
}

// The tests of this file need macOS (`ditto`, `codesign`).
#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::Version;
    use crate::download::tests::temp_dir;
    use crate::services::install::bundle::{Helper, schedule_with};

    /// A tiny `Flux.app` of `version`, ad-hoc signed.
    #[cfg(target_os = "macos")]
    fn fake_app(dir: &Path, version: &str, marker: &str) -> PathBuf {
        let app = dir.join("Flux.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(
            app.join("Contents/Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>dev.flux.test</string>
<key>CFBundleExecutable</key><string>flux</string>
<key>CFBundleShortVersionString</key><string>{version}</string>
<key>CFBundleVersion</key><string>{version}</string>
<key>FluxMarker</key><string>{marker}</string>
</dict></plist>"#
            ),
        )
        .unwrap();
        let exe = app.join("Contents/MacOS/flux");
        std::fs::write(&exe, format!("#!/bin/sh\n# {marker}\nexit 0\n")).unwrap();
        run(Command::new("/bin/chmod").arg("755").arg(&exe)).unwrap();
        run(Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&app))
        .unwrap();
        app
    }

    #[cfg(target_os = "macos")]
    fn zip(app: &Path, archive: &Path) {
        run(Command::new("/usr/bin/ditto")
            .args(["-c", "-k", "--keepParent"])
            .arg(app)
            .arg(archive))
        .unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn prepares_a_signed_bundle() {
        let root = temp_dir("prepare it's");
        let build = root.join("build");
        let app = fake_app(&build, "0.2.0", "new");
        let requirement = designated_requirement(&app).unwrap();
        assert!(requirement.contains("cdhash"), "{requirement}");
        let cache = root.join("cache 0.2.0");
        std::fs::create_dir_all(&cache).unwrap();
        let archive = cache.join("Flux-0.2.0-macos-aarch64.zip");
        zip(&app, &archive);
        let version = Version::parse("0.2.0").unwrap();

        let prepared = prepare_with_requirement(&archive, &version, Some(&requirement)).unwrap();
        assert_eq!(prepared.app, cache.join("unpacked/Flux.app"));
        assert_eq!(prepared.version, version);
        // Unpacking again starts from a fresh folder.
        prepare_with_requirement(&archive, &version, None).unwrap();

        let other = fake_app(&root.join("other"), "0.2.0", "other");
        let foreign = designated_requirement(&other).unwrap();
        let err = prepare_with_requirement(&archive, &version, Some(&foreign)).unwrap_err();
        assert!(err.contains("same certificate"), "{err}");

        let err = prepare_with_requirement(&archive, &Version::parse("0.3.0").unwrap(), None)
            .unwrap_err();
        assert!(err.contains("Flux 0.2.0"), "{err}");

        // A bundle changed after signing.
        std::fs::write(app.join("Contents/MacOS/flux"), "#!/bin/sh\nexit 1\n").unwrap();
        let tampered = cache.join("tampered.zip");
        zip(&app, &tampered);
        let err = prepare_with_requirement(&tampered, &version, None).unwrap_err();
        assert!(err.contains("code signature"), "{err}");

        let err = prepare_with_requirement(&root.join("missing.zip"), &version, None).unwrap_err();
        assert!(err.contains("unpacked"), "{err}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn swaps_after_quit() {
        let root = temp_dir("swap \"q\" it's");
        let installed = fake_app(&root.join("Applications"), "0.1.0", "old");
        let new = fake_app(&root.join("cache/unpacked"), "0.2.0", "new");
        let trash = root.join("Trash");
        let log = root.join("Logs/update.log");
        let mut child = Command::new("/bin/sleep").arg("0.3").spawn().unwrap();
        let prepared = Prepared {
            app: new.clone(),
            target: installed.clone(),
            version: Version::parse("0.2.0").unwrap(),
        };
        let helper = Helper {
            log: log.clone(),
            trash: trash.clone(),
            relaunch: false,
            env: Vec::new(),
        };
        schedule_with(
            &prepared,
            child.id(),
            &["--x".into(), "it's".into()],
            &helper,
        )
        .unwrap();
        child.wait().unwrap();

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !std::fs::read_to_string(&log).is_ok_and(|text| text.contains("done")) {
            assert!(
                std::time::Instant::now() < deadline,
                "the helper didn't finish"
            );
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let plist = std::fs::read_to_string(installed.join("Contents/Info.plist")).unwrap();
        assert!(plist.contains("<string>new</string>"), "{plist}");
        assert!(!new.exists());
        let old = trash.join(format!("Flux {}.app", crate::current_version()));
        let old_plist = std::fs::read_to_string(old.join("Contents/Info.plist")).unwrap();
        assert!(old_plist.contains("<string>old</string>"));
        let text = std::fs::read_to_string(&log).unwrap();
        assert!(text.contains("Flux 0.2.0 installed"), "{text}");
        assert!(text.contains("not opening Flux"), "{text}");
    }
}

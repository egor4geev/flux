use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::services::install::bundle::{Helper, Prepared};
use crate::services::install::folder;

/// Starts the helper that swaps the bundles once the process `pid` exits, then opens the new one
/// with `relaunch` arguments. Call right before quitting.
pub fn schedule(prepared: &Prepared, pid: u32, relaunch: &[String]) -> Result<(), String> {
    schedule_with(prepared, pid, relaunch, &Helper::user())
}

/// [`schedule`] with another log, Trash and relaunch.
pub fn schedule_with(
    prepared: &Prepared,
    pid: u32,
    relaunch: &[String],
    helper: &Helper,
) -> Result<(), String> {
    // Windows: no helper, the files are swapped right away (the running Flux.exe is renamed).
    if cfg!(windows) {
        return folder::install(prepared, pid, relaunch, helper);
    }
    let script = helper_script(prepared, pid, relaunch, helper);
    let dir = prepared
        .app
        .parent()
        .and_then(Path::parent)
        .unwrap_or(Path::new("/tmp"));
    let path = dir.join("install-update.sh");
    std::fs::write(&path, script).map_err(|err| format!("{}: {err}", path.display()))?;
    let mut command = Command::new("/usr/bin/nohup");
    command
        .arg("/bin/sh")
        .arg(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command
        .spawn()
        .map_err(|err| format!("The update's helper couldn't start: {err}"))?;
    Ok(())
}

/// The helper: wait for Flux to quit, old bundle to the Trash (or aside), new one in its place,
/// the old one back on any failure, then open Flux — whichever is in place.
fn helper_script(prepared: &Prepared, pid: u32, relaunch: &[String], helper: &Helper) -> String {
    let old_name = format!("Flux {}", crate::current_version());
    let trashed = unique(&helper.trash, &old_name);
    let target = &prepared.target;
    let aside = target.with_file_name(format!(
        ".{}.flux-old-{}",
        target
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Flux.app".into()),
        std::process::id()
    ));
    let args: Vec<String> = relaunch.iter().map(|arg| quote(arg)).collect();
    let env: String = helper
        .env
        .iter()
        .map(|(name, value)| format!("--env {} ", quote(&format!("{name}={value}"))))
        .collect();
    let open = if helper.relaunch {
        if args.is_empty() {
            format!("open {env}\"$TARGET\"")
        } else {
            format!("open {env}\"$TARGET\" --args {}", args.join(" "))
        }
    } else {
        "log \"not opening Flux (FLUX_UPDATE_NO_RELAUNCH)\"".to_string()
    };
    format!(
        r#"#!/bin/sh
# Flux's update helper (flux-update::install): swaps Flux.app once Flux has quit.
PID={pid}
NEW={new}
TARGET={target}
TRASH_DIR={trash_dir}
TRASHED={trashed}
ASIDE={aside}
LOG={log}
VERSION={version}
mkdir -p "$(dirname "$LOG")" 2>/dev/null
log() {{ printf '%s %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$*" >> "$LOG"; }}
relaunch() {{
  {open}
}}
log "update to Flux $VERSION: waiting for Flux (pid $PID) to quit"
i=0
while kill -0 "$PID" 2>/dev/null; do
  i=$((i + 1))
  if [ "$i" -ge 1200 ]; then
    log "Flux didn't quit in 2 minutes: update cancelled"
    exit 1
  fi
  sleep 0.1
done
OLD=""
if [ -e "$TARGET" ]; then
  if mkdir -p "$TRASH_DIR" 2>/dev/null && mv "$TARGET" "$TRASHED" 2>>"$LOG"; then
    OLD="$TRASHED"
    log "the old Flux moved to $TRASHED"
  elif mv "$TARGET" "$ASIDE" 2>>"$LOG"; then
    OLD="$ASIDE"
    log "the old Flux moved aside to $ASIDE"
  else
    log "the old Flux can't be moved: update cancelled"
    relaunch
    exit 1
  fi
fi
if mv "$NEW" "$TARGET" 2>>"$LOG"; then
  log "Flux $VERSION installed at $TARGET"
  if [ "$OLD" = "$ASIDE" ]; then
    rm -rf "$ASIDE"
  fi
else
  log "the new Flux can't be put in place: restoring the old one"
  if [ -n "$OLD" ] && ! mv "$OLD" "$TARGET" 2>>"$LOG"; then
    log "the old Flux couldn't be restored: it is at $OLD"
  fi
fi
relaunch
log "done"
"#,
        new = quote_path(&prepared.app),
        target = quote_path(target),
        trash_dir = quote_path(&helper.trash),
        trashed = quote_path(&trashed),
        aside = quote_path(&aside),
        log = quote_path(&helper.log),
        version = quote(&prepared.version.to_string()),
    )
}

/// `dir/<name>.app`, or `dir/<name> 2.app`… if taken.
fn unique(dir: &Path, name: &str) -> PathBuf {
    let mut candidate = dir.join(format!("{name}.app"));
    let mut n = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{name} {n}.app"));
        n += 1;
    }
    candidate
}

/// A word for `/bin/sh`: single quotes, a `'` inside as `'\''`.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn quote_path(path: &Path) -> String {
    quote(&path.to_string_lossy())
}

// The tests of this file run `/bin/sh`.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::Version;

    // `/bin/sh` quoting for the macOS helper script.
    #[cfg(unix)]
    #[test]
    fn quoting() {
        assert_eq!(quote("plain"), "'plain'");
        assert_eq!(quote("it's"), "'it'\\''s'");
        let output = Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("printf %s {}", quote("a 'b' $HOME \"c\" `d`")))
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "a 'b' $HOME \"c\" `d`"
        );
    }

    // The macOS helper is a `/bin/sh` script.
    #[cfg(unix)]
    #[test]
    fn script_relaunches_with_arguments() {
        let prepared = Prepared {
            app: PathBuf::from("/c/unpacked/Flux.app"),
            target: PathBuf::from("/Applications/Flux.app"),
            version: Version::parse("0.2.0").unwrap(),
        };
        let helper = Helper {
            log: PathBuf::from("/l/update.log"),
            trash: PathBuf::from("/t"),
            relaunch: true,
            env: Vec::new(),
        };
        let script = helper_script(&prepared, 42, &["/my project".into()], &helper);
        assert!(
            script.contains("open \"$TARGET\" --args '/my project'"),
            "{script}"
        );
        assert!(script.contains("PID=42"));
        let bare = helper_script(&prepared, 42, &[], &helper);
        assert!(bare.contains("open \"$TARGET\"\n"), "{bare}");
        let profile = Helper {
            env: vec![("FLUX_SETTINGS_FILE".into(), "/tmp/a b/settings.json".into())],
            ..helper.clone()
        };
        let with_env = helper_script(&prepared, 42, &[], &profile);
        assert!(
            with_env.contains("open --env 'FLUX_SETTINGS_FILE=/tmp/a b/settings.json' \"$TARGET\""),
            "{with_env}"
        );
        let status = Command::new("/bin/sh")
            .arg("-n")
            .arg("-c")
            .arg(&script)
            .status()
            .unwrap();
        assert!(status.success());
    }
}

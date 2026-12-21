use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use log::Level;

use crate::app::feedback::{self, SystemInfo};
use crate::app::services::log::{
    Filter, HOME, KEEP_CRASHES, Logger, MACHINE, Sink, prune_crashes, set_panic_hook,
};
#[cfg(test)]
use crate::app::services::log::{
    LOG_TAIL, MAX_BACKTRACE, crash_reports, follows_a_panic, log_tail, offered_marker,
    parse_report, report_text, take_unreported_in, tilde, trim_backtrace, write_report,
};

/// The log of the run that owns the folder, and the stem of its older files.
pub(in crate::app::services::log) const MAIN_STEM: &str = "flux";

/// How many logs are kept: this run's and the four before it.
pub(in crate::app::services::log) const KEEP_LOGS: usize = 5;

/// A second Flux keeps its log and the one it moved on from.
pub(in crate::app::services::log) const KEEP_SECOND: usize = 2;

/// The logs of earlier second processes kept (the newest).
pub(in crate::app::services::log) const KEEP_SECOND_RUNS: usize = 3;

/// The lock the Flux that owns `flux.log` holds while it runs.
pub(in crate::app::services::log) const LOCK: &str = ".flux.lock";

/// A log moves on to a new file past this size (as `idea.log` does at 10 MB).
pub(in crate::app::services::log) const MAX_LOG_BYTES: u64 = 10 * 1024 * 1024;

/// How often the log's size is checked.
const SIZE_CHECK: Duration = Duration::from_secs(5);

pub(in crate::app::services::log) static DIR: OnceLock<PathBuf> = OnceLock::new();

pub(in crate::app::services::log) static SINK: OnceLock<Sink> = OnceLock::new();

static LOGGER: Logger = Logger {
    filter: OnceLock::new(),
};

/// The logs' folder: `~/Library/Logs/Flux` (the plugins' logs are in `plugins/` inside), or
/// `FLUX_LOG_DIR`.
pub fn dir() -> PathBuf {
    DIR.get().cloned().unwrap_or_else(default_dir)
}

/// This run's log: `flux.log` in [`dir`] (`flux-<pid>.log` when another Flux owns that one).
pub fn file() -> PathBuf {
    match SINK.get() {
        Some(sink) => sink.path.clone(),
        None => dir().join(format!("{MAIN_STEM}.log")),
    }
}

/// First thing in `main`: keeps the previous runs' logs, opens this run's, sends the `log` records
/// and stderr there, and sets the panic hook that writes crash reports.
pub fn start() {
    let dir = start_dir();
    let _ = DIR.set(dir.clone());
    if let Some(home) = flux_platform::paths::home().map(std::ffi::OsString::from) {
        let _ = HOME.set(home.to_string_lossy().trim_end_matches('/').to_string());
    }
    let machine = MACHINE.get_or_init(feedback::machine);
    let spec = std::env::var("FLUX_LOG").unwrap_or_default();
    let filter = Filter::parse(&spec);
    let max = filter.max();
    let _ = LOGGER.filter.set(filter);
    match Sink::open(&dir) {
        Ok(sink) => {
            let owner = sink.lock.is_some();
            let second = (!owner).then(|| sink.path.clone());
            if SINK.set(sink).is_ok() {
                if owner {
                    prune_crashes(&dir, KEEP_CRASHES);
                }
                watch_size();
            }
            write_header(machine, &spec, second.as_deref());
        }
        Err(error) => eprintln!("flux: no log in {}: {error}", dir.display()),
    }
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(max);
    }
    set_panic_hook();
}

// --- The log ---

/// The folder `start` logs in: `FLUX_LOG_DIR`; a UI scenario's own temporary one; the user's.
fn start_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("FLUX_LOG_DIR").filter(|dir| !dir.is_empty()) {
        return PathBuf::from(dir);
    }
    #[cfg(feature = "scenario")]
    if std::env::var_os("FLUX_SCENARIO").is_some() {
        return std::env::temp_dir().join(format!("flux-scenario-logs-{}", std::process::id()));
    }
    default_dir()
}

fn default_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("FLUX_LOG_DIR").filter(|dir| !dir.is_empty()) {
        return PathBuf::from(dir);
    }
    flux_platform::paths::logs_dir()
        .unwrap_or_else(|| flux_platform::paths::logs_dir_in(&std::env::temp_dir()))
}

/// `<stem>.log` → `<stem>.1.log` → … → `<stem>.<keep - 1>.log`; the oldest goes. Missing files are
/// skipped; errors are ignored (the log is a convenience, not a reason not to start).
pub(in crate::app::services::log) fn rotate(dir: &Path, stem: &str, keep: usize) {
    let name = |n: usize| match n {
        0 => dir.join(format!("{stem}.log")),
        n => dir.join(format!("{stem}.{n}.log")),
    };
    if keep < 2 {
        let _ = fs::remove_file(name(0));
        return;
    }
    let _ = fs::remove_file(name(keep - 1));
    for n in (0..keep - 1).rev() {
        let _ = fs::rename(name(n), name(n + 1));
    }
}

/// The logs of second Flux processes that have ended: the newest `keep` stay.
pub(in crate::app::services::log) fn prune_second_logs(dir: &Path, keep: usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    // pid → the newest change of its files.
    let mut runs: Vec<(u32, SystemTime)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(pid) = second_log_pid(&name) else {
            continue;
        };
        let changed = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .unwrap_or(UNIX_EPOCH);
        match runs.iter_mut().find(|(known, _)| *known == pid) {
            Some((_, newest)) => *newest = (*newest).max(changed),
            None => runs.push((pid, changed)),
        }
    }
    runs.retain(|(pid, _)| !process_alive(*pid));
    runs.sort_by_key(|run| std::cmp::Reverse(run.1));
    for (pid, _) in runs.into_iter().skip(keep) {
        let stem = format!("{MAIN_STEM}-{pid}");
        rotate(dir, &stem, 1);
        for n in 1..KEEP_SECOND {
            let _ = fs::remove_file(dir.join(format!("{stem}.{n}.log")));
        }
    }
}

/// `flux-123.log`, `flux-123.1.log` → 123.
fn second_log_pid(name: &str) -> Option<u32> {
    let rest = name.strip_prefix(MAIN_STEM)?.strip_prefix('-')?;
    let digits = rest.split('.').next()?;
    let tail = &rest[digits.len()..];
    let numbered = tail
        .strip_prefix('.')
        .and_then(|tail| tail.strip_suffix(".log"))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    (tail == ".log" || numbered).then(|| digits.parse().ok())?
}

fn process_alive(pid: u32) -> bool {
    flux_platform::process::alive(pid)
}

/// Every few seconds: a log past [`MAX_LOG_BYTES`] moves on to a new file.
fn watch_size() {
    let _ = std::thread::Builder::new()
        .name("flux-log".into())
        .spawn(|| {
            loop {
                std::thread::sleep(SIZE_CHECK);
                if let Some(sink) = SINK.get() {
                    sink.move_on_past(MAX_LOG_BYTES);
                }
            }
        });
}

/// The first lines of a run's log: the version and the Mac, the levels if set, and whose
/// `flux.log` it isn't.
fn write_header(machine: &SystemInfo, spec: &str, second: Option<&Path>) {
    let now = SystemTime::now();
    let mut text = header_line(
        now,
        &format!(
            "Flux {} started, pid {}",
            machine.version,
            std::process::id()
        ),
    );
    let mac = [machine.macos.as_str(), machine.hardware.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    if !mac.is_empty() {
        text.push_str(&header_line(now, &mac));
    }
    if !spec.is_empty() {
        text.push_str(&header_line(now, &format!("FLUX_LOG={spec}")));
    }
    if let Some(path) = second {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        text.push_str(&header_line(
            now,
            &format!("another Flux writes {MAIN_STEM}.log: this one writes {name}"),
        ));
    }
    write_line(&text);
}

pub(in crate::app::services::log) fn header_line(at: SystemTime, message: &str) -> String {
    line(at, Level::Info, "flux", format_args!("{message}"))
}

/// A record's line: `2026-10-15 14:03:12.345 WARN  gpui::window: …`.
pub(in crate::app::services::log) fn line(
    at: SystemTime,
    level: Level,
    target: &str,
    message: fmt::Arguments,
) -> String {
    format!("{} {level:<5} {target}: {message}\n", timestamp(at))
}

/// Into the log (and to stderr when someone reads it); to stderr only when there's no log.
pub(in crate::app::services::log) fn write_line(text: &str) {
    let Some(sink) = SINK.get() else {
        let _ = io::stderr().write_all(text.as_bytes());
        return;
    };
    let _ = lock(&sink.file).write_all(text.as_bytes());
    if sink.echo {
        let _ = io::stderr().write_all(text.as_bytes());
    }
}

/// [`write_line`] from a panic hook: the log's lock may be held — by the very thread that panicked
/// while writing — so a busy lock means a descriptor of its own.
pub(in crate::app::services::log) fn write_line_in_panic(text: &str) {
    let Some(sink) = SINK.get() else {
        let _ = io::stderr().write_all(text.as_bytes());
        return;
    };
    match sink.file.try_lock() {
        Ok(mut file) => {
            let _ = file.write_all(text.as_bytes());
        }
        Err(_) => {
            if let Ok(mut file) = OpenOptions::new().append(true).open(&sink.path) {
                let _ = file.write_all(text.as_bytes());
            }
        }
    }
    if sink.echo {
        let _ = io::stderr().write_all(text.as_bytes());
    }
}

pub(in crate::app::services::log) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Flux's own crates: the app (`flux`) and `flux_*`.
pub(in crate::app::services::log) fn is_flux(target: &str) -> bool {
    let krate = target.split("::").next().unwrap_or_default();
    krate == "flux" || krate.starts_with("flux_")
}

// --- Time ---

/// Local time of `at`: (year, month, day, hour, minute, second, millisecond).
pub(in crate::app::services::log) fn local(at: SystemTime) -> (i64, u32, u32, u32, u32, u32, u32) {
    let since = at.duration_since(UNIX_EPOCH).unwrap_or_default();
    let seconds = since.as_secs() as i64;
    let local = seconds + i64::from(flux_platform::time::local_utc_offset(seconds));
    let (year, month, day, hour, minute, second) = flux_platform::time::civil(local);
    (
        year,
        month,
        day,
        hour,
        minute,
        second,
        since.subsec_millis(),
    )
}

/// "2026-10-15 14:03:12.345".
fn timestamp(at: SystemTime) -> String {
    let (year, month, day, hour, minute, second, milli) = local(at);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{milli:03}")
}

/// "2026-10-15 14:03:12": a report's time.
pub(in crate::app::services::log) fn report_time(at: SystemTime) -> String {
    let (year, month, day, hour, minute, second, _) = local(at);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
}

/// "2026-10-15-14-03-12": a report's file name.
pub(in crate::app::services::log) fn file_stamp(at: SystemTime) -> String {
    let (year, month, day, hour, minute, second, _) = local(at);
    format!("{year:04}-{month:02}-{day:02}-{hour:02}-{minute:02}-{second:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::services::log::{Crash, clip, mark_offered, notice};
    use log::LevelFilter;
    use std::fs::File;

    /// A fresh folder, removed when the test is over.
    struct Folder(PathBuf);

    impl std::ops::Deref for Folder {
        type Target = Path;

        fn deref(&self) -> &Path {
            &self.0
        }
    }

    impl AsRef<Path> for Folder {
        fn as_ref(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn folder(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!(
            "flux-app-log-test-{name}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    fn read(path: PathBuf) -> String {
        fs::read_to_string(path).unwrap_or_default()
    }

    #[test]
    fn previous_runs_move_one_step_and_the_oldest_goes() {
        let dir = folder("rotate");
        for (name, text) in [
            ("flux.log", "run 5"),
            ("flux.1.log", "run 4"),
            ("flux.2.log", "run 3"),
            ("flux.3.log", "run 2"),
            ("flux.4.log", "run 1"),
        ] {
            fs::write(dir.join(name), text).unwrap();
        }
        rotate(&dir, "flux", 5);
        assert!(!dir.join("flux.log").exists());
        assert_eq!(read(dir.join("flux.1.log")), "run 5");
        assert_eq!(read(dir.join("flux.4.log")), "run 2");
        assert!(!dir.join("flux.5.log").exists());
        // Gaps are fine: the first run has only flux.log.
        let dir = folder("rotate-first");
        fs::write(dir.join("flux.log"), "first").unwrap();
        rotate(&dir, "flux", 5);
        assert_eq!(read(dir.join("flux.1.log")), "first");
        rotate(&dir, "flux", 5);
        assert_eq!(read(dir.join("flux.2.log")), "first");
    }

    #[test]
    fn the_first_flux_owns_the_log_and_a_second_one_writes_its_own() {
        let dir = folder("owner");
        fs::write(dir.join("flux.log"), "the run before").unwrap();
        let first = Sink::open_in(&dir).unwrap();
        assert!(first.lock.is_some());
        assert_eq!(first.path, dir.join("flux.log"));
        assert_eq!(read(dir.join("flux.1.log")), "the run before");
        lock(&first.file).write_all(b"first\n").unwrap();
        // flock is per open file: a second open in this process stands for a second Flux.
        let second = Sink::open_in(&dir).unwrap();
        assert!(second.lock.is_none());
        assert_eq!(
            second.path,
            dir.join(format!("flux-{}.log", std::process::id()))
        );
        // The second one rotated nothing of the first one's.
        assert_eq!(read(dir.join("flux.log")), "first\n");
        assert_eq!(read(dir.join("flux.1.log")), "the run before");
        drop(first);
        // Git commands start with a fork (`pre_exec`): a git another test starts at this moment
        // holds a copy of every open file, the lock's too, until git runs. The lock goes with it.
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        let third = loop {
            let sink = Sink::open_in(&dir).unwrap();
            if sink.lock.is_some() || std::time::Instant::now() >= deadline {
                break sink;
            }
            drop(sink);
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(third.lock.is_some(), "the lock goes with its Flux");
    }

    #[test]
    fn a_log_past_its_size_moves_on_to_a_new_file() {
        let dir = folder("cap");
        let sink = Sink::open_in(&dir).unwrap();
        lock(&sink.file).write_all(&[b'x'; 300]).unwrap();
        assert!(!sink.move_on_past(1000));
        lock(&sink.file).write_all(&[b'y'; 800]).unwrap();
        assert!(sink.move_on_past(1000));
        let earlier = read(dir.join("flux.1.log"));
        assert_eq!(earlier.len(), 1100);
        let now = read(dir.join("flux.log"));
        assert!(now.contains("it goes on here"), "{now}");
        lock(&sink.file).write_all(b"more\n").unwrap();
        assert!(read(dir.join("flux.log")).ends_with("more\n"));
    }

    #[test]
    fn ended_second_processes_keep_their_last_logs() {
        let dir = folder("second");
        let alive = std::process::id();
        // Pids past macOS's pid_max: no such processes.
        let dead = [9_000_001_u32, 9_000_002, 9_000_003, 9_000_004, 9_000_005];
        for (n, pid) in dead.iter().enumerate() {
            let path = dir.join(format!("flux-{pid}.log"));
            fs::write(&path, "x").unwrap();
            let at = UNIX_EPOCH + Duration::from_secs(1_000 + n as u64);
            File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(at)
                .unwrap();
        }
        let older = dir.join(format!("flux-{}.1.log", dead[0]));
        fs::write(&older, "x").unwrap();
        let at = UNIX_EPOCH + Duration::from_secs(1_000);
        File::options()
            .write(true)
            .open(&older)
            .unwrap()
            .set_modified(at)
            .unwrap();
        fs::write(dir.join(format!("flux-{alive}.log")), "x").unwrap();
        fs::write(dir.join("flux.log"), "x").unwrap();
        prune_second_logs(&dir, 3);
        let left = |pid: u32| dir.join(format!("flux-{pid}.log")).exists();
        assert!(!left(dead[0]) && !left(dead[1]));
        assert!(!dir.join(format!("flux-{}.1.log", dead[0])).exists());
        assert!(left(dead[2]) && left(dead[3]) && left(dead[4]));
        assert!(left(alive), "a running Flux's log stays");
        assert!(dir.join("flux.log").exists());
        assert_eq!(second_log_pid("flux-123.log"), Some(123));
        assert_eq!(second_log_pid("flux-123.1.log"), Some(123));
        assert_eq!(second_log_pid("flux.1.log"), None);
        assert_eq!(second_log_pid("flux-x.log"), None);
        assert_eq!(second_log_pid("flux-123.log.bak"), None);
    }

    #[test]
    fn a_record_is_a_line_with_the_time_level_and_target() {
        let at = UNIX_EPOCH + Duration::from_millis(1_760_526_192_345);
        let text = line(
            at,
            Level::Warn,
            "gpui::window",
            format_args!("no {}", "frame"),
        );
        let (time, rest) = text.split_at(23);
        let bytes = time.as_bytes();
        assert!(
            bytes[4] == b'-'
                && bytes[7] == b'-'
                && bytes[10] == b' '
                && bytes[13] == b':'
                && bytes[19] == b'.',
            "{text}"
        );
        assert!(time.ends_with(".345"), "{text}");
        assert_eq!(rest, " WARN  gpui::window: no frame\n");
        let text = line(at, Level::Error, "flux", format_args!("x"));
        assert!(text.ends_with(" ERROR flux: x\n"), "{text}");
    }

    #[test]
    fn levels_are_info_for_flux_and_warn_for_the_rest_unless_flux_log_says() {
        let filter = Filter::parse("");
        assert_eq!(filter.level("flux::app_log"), LevelFilter::Info);
        assert_eq!(filter.level("flux_lsp::client"), LevelFilter::Info);
        assert_eq!(filter.level("gpui::window"), LevelFilter::Warn);
        assert_eq!(filter.level("fluxion"), LevelFilter::Warn);
        assert_eq!(filter.max(), LevelFilter::Info);
        let filter = Filter::parse("debug");
        assert_eq!(filter.level("gpui"), LevelFilter::Debug);
        let filter = Filter::parse(" gpui=info, flux_lsp=trace ,error,bogus=nope, gpui::text=off");
        assert_eq!(filter.level("gpui::window"), LevelFilter::Info);
        assert_eq!(filter.level("gpui::text"), LevelFilter::Off);
        assert_eq!(filter.level("gpui::text::shaper"), LevelFilter::Off);
        assert_eq!(filter.level("gpuix"), LevelFilter::Error);
        assert_eq!(filter.level("flux_lsp"), LevelFilter::Trace);
        assert_eq!(filter.level("flux::editor"), LevelFilter::Error);
        assert_eq!(filter.max(), LevelFilter::Trace);
    }

    fn sample_crash() -> Crash {
        Crash {
            message: "index out of bounds: the len is 3 but the index is 5\nsecond line".into(),
            location: "flux-app/src/editor.rs:120:9".into(),
            thread: "main".into(),
            backtrace: [
                "   7: flux::editor::Editor::paint",
                "             at ./src/editor.rs:120:9",
                "   8: gpui::window::Window::draw",
            ]
            .join("\n"),
            version: "0.1.0 (ca086c2)".into(),
            time: "2026-10-15 14:03:12".into(),
            file: PathBuf::from("/tmp/crash.txt"),
        }
    }

    #[test]
    fn a_crash_report_reads_back_as_written() {
        let crash = sample_crash();
        let machine = SystemInfo {
            version: crash.version.clone(),
            macos: "macOS 26.1 (25B78)".into(),
            hardware: "Apple M3 Pro, arm64".into(),
            ..SystemInfo::default()
        };
        let text = report_text(&crash, &machine, "line one\nTime: not a fact");
        assert!(
            text.starts_with("Flux crash report\n\nTime: 2026-10-15 14:03:12\n"),
            "{text}"
        );
        // The line is labeled with the system's name: "macOS:", on Windows "Windows:".
        let system = format!(
            "\n{}: macOS 26.1 (25B78)\nHardware: Apple M3 Pro, arm64\n",
            crate::app::feedback::SYSTEM_NAME
        );
        assert!(text.contains(&system), "{text}");
        assert!(
            text.contains("\nMessage:\n    index out of bounds"),
            "{text}"
        );
        assert!(
            text.contains("\n    line one\n    Time: not a fact\n"),
            "{text}"
        );
        let read = parse_report(&text, crash.file.clone()).unwrap();
        assert_eq!(read, crash);
        // What a following panic adds doesn't change it.
        let more = format!(
            "{text}\nThen: panic in a function that cannot unwind (x.rs:1:1): Flux quit.\n"
        );
        assert_eq!(parse_report(&more, crash.file.clone()).unwrap(), crash);
        assert_eq!(parse_report("not a report", PathBuf::new()), None);
    }

    #[test]
    fn the_stack_starts_where_the_panic_happened() {
        // As Rust 1.99 prints a worker thread's stack (the hook's frames named as in Flux).
        let backtrace = [
            "   0: std::backtrace_rs::backtrace::libunwind::trace",
            "             at /rustc/x/library/std/src/../../backtrace/src/libunwind.rs:117:9",
            concat!(
                "   1: std::backtrace_rs::backtrace::trace_unsynchronized::",
                "<<std::backtrace::Backtrace>::create::{closure#0}>"
            ),
            "   2: <std::backtrace::Backtrace>::create",
            "   3: flux::app::log::on_panic",
            "   4: flux::app::log::set_panic_hook::{closure#0}",
            concat!(
                "   5: <alloc::boxed::Box<dyn for<'a, 'b> core::ops::function::Fn<(&'a ",
                "std::panic::PanicHookInfo<'b>,), Output = ()> + core::marker::Send + ",
                "core::marker::Sync> as core::ops::function::Fn<(&std::panic::PanicHookInfo,)>>",
                "::call"
            ),
            "   6: std::panicking::panic_with_hook",
            "   7: std::panicking::panic_handler::{closure#0}",
            "   8: std::sys::backtrace::__rust_end_short_backtrace::<_, !>",
            "   9: __rustc::rust_begin_unwind",
            "  10: core::panicking::panic_fmt",
            "  11: core::panicking::panic",
            "  12: core::option::unwrap_failed",
            "  13: <core::option::Option<u8>>::unwrap",
            "  14: flux::editor::Editor::paint",
            "             at ./src/editor.rs:120:9",
            "  15: std::sys::backtrace::__rust_begin_short_backtrace::<_, ()>",
            "  16: std::panicking::catch_unwind::do_call::<(), ()>",
            "  17: <std::sys::thread::unix::Thread>::new::thread_start",
        ]
        .join("\n");
        assert_eq!(
            trim_backtrace(&backtrace),
            backtrace.lines().skip(14).collect::<Vec<_>>().join("\n"),
            "the stack from the unwrap down, the thread's start included"
        );
        let only_machinery = "   0: std::backtrace_rs::backtrace::libunwind::trace";
        assert_eq!(trim_backtrace(only_machinery), only_machinery);
        assert_eq!(trim_backtrace("disabled backtrace"), "disabled backtrace");
        let long = (0..20_000)
            .map(|n| format!("  {n}: frame::number_{n}\n"))
            .collect::<String>();
        let trimmed = trim_backtrace(&long);
        assert!(trimmed.len() <= MAX_BACKTRACE + 8 && trimmed.ends_with('…'));
    }

    #[test]
    fn the_newest_report_is_offered_once() {
        let dir = folder("offer");
        let at = |seconds: u64| UNIX_EPOCH + Duration::from_secs(1_760_000_000 + seconds);
        let mut paths = Vec::new();
        for (n, message) in ["old", "older still", "newest"].iter().enumerate() {
            let crash = Crash {
                message: message.to_string(),
                ..sample_crash()
            };
            let text = report_text(&crash, &SystemInfo::default(), "");
            let path = write_report(&dir, at(n as u64), &text).unwrap();
            let modified = at([10, 5, 20][n]);
            File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(modified)
                .unwrap();
            paths.push(path);
        }
        // Two reports of the same second don't overwrite each other.
        let again = write_report(&dir, at(2), "x").unwrap();
        assert_ne!(again, paths[2]);
        fs::remove_file(again).unwrap();
        let crash = take_unreported_in(&dir).unwrap();
        assert_eq!(crash.message, "newest");
        assert_eq!(crash.file, paths[2]);
        assert!(paths.iter().all(|path| offered_marker(path).exists()));
        assert_eq!(take_unreported_in(&dir), None);
        assert!(!mark_offered(&paths[0]), "a marker is made once");
    }

    #[test]
    fn only_the_last_reports_are_kept() {
        let dir = folder("prune");
        for n in 0..13_u64 {
            let at = UNIX_EPOCH + Duration::from_secs(1_760_000_000 + n);
            let path = write_report(&dir, at, "Flux crash report\n").unwrap();
            File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(at)
                .unwrap();
            if n < 4 {
                assert!(mark_offered(&path));
            }
        }
        fs::write(dir.join(".crash-gone.txt.offered"), "").unwrap();
        prune_crashes(&dir, 10);
        assert_eq!(crash_reports(&dir).len(), 10);
        let markers: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".offered"))
            .collect();
        // Of the four offered, the three oldest went with their reports; the strays too.
        assert_eq!(markers.len(), 1, "{markers:?}");
    }

    #[test]
    fn the_log_tail_starts_at_a_line() {
        let dir = folder("tail");
        let path = dir.join("flux.log");
        let mut text = String::new();
        for n in 0..2000 {
            text.push_str(&format!("line number {n}\n"));
        }
        fs::write(&path, &text).unwrap();
        let tail = log_tail(&path);
        assert!(tail.len() <= LOG_TAIL as usize);
        assert!(tail.starts_with("line number "), "{}", &tail[..40]);
        assert!(tail.ends_with("line number 1999"));
        fs::write(&path, "short\n").unwrap();
        assert_eq!(log_tail(&path), "short");
        assert_eq!(log_tail(&dir.join("missing.log")), "");
    }

    #[test]
    fn a_report_names_the_home_folder_as_tilde() {
        let home = "/Users/someone";
        assert_eq!(
            tilde(
                "at /Users/someone/.cargo/registry/x.rs:1:1 and /Users/someone2/y",
                home
            ),
            "at ~/.cargo/registry/x.rs:1:1 and /Users/someone2/y"
        );
        assert_eq!(tilde("/Users/someone/a", ""), "/Users/someone/a");
    }

    #[test]
    fn follow_up_panics_and_clipping() {
        assert!(follows_a_panic("panic in a function that cannot unwind"));
        assert!(follows_a_panic("panic in a destructor during cleanup"));
        assert!(!follows_a_panic("index out of bounds"));
        assert_eq!(clip("привет", 3), "п");
        assert_eq!(clip("abc", 10), "abc");
    }

    #[test]
    fn the_notice_says_when_and_what() {
        let crash = sample_crash();
        let notification = notice(&crash, true);
        assert_eq!(notification.title.as_ref(), "Flux quit unexpectedly");
        assert_eq!(
            notification.body.as_ref().map(|body| body.as_ref()),
            Some("2026-10-15 14:03 · index out of bounds: the len is 3 but the index is 5")
        );
        assert!(notification.offers(&["help::ReportCrash", "help::RevealCrash"]));
        assert!(notification.sticky);
        assert_eq!(
            notice(&crash, false).title.as_ref(),
            "Flux ran into an error"
        );
    }
}

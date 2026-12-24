use std::backtrace::Backtrace;
use std::cell::RefCell;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read as _, Seek as _, SeekFrom, Write as _};
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use futures::channel::mpsc;
use log::Level;

use crate::app::feedback::SystemInfo;
use crate::app::services::log::{
    Crash, DIR, SINK, dir, file_stamp, line, report_time, write_line_in_panic,
};

/// Crash reports kept.
pub(in crate::app::services::log) const KEEP_CRASHES: usize = 10;

/// At most this many crash reports per run: a panic in a loop doesn't fill the disk.
const MAX_CRASHES_PER_RUN: usize = 5;

/// The bounds of a report's parts, in bytes.
const MAX_MESSAGE: usize = 16 * 1024;

pub(in crate::app::services::log) const MAX_BACKTRACE: usize = 256 * 1024;

/// How much of the log's end goes into a crash report.
pub(in crate::app::services::log) const LOG_TAIL: u64 = 8 * 1024;

/// The machinery of a panic and of this hook is cut from the top of a report's stack: looked for
/// in this many first frames.
const MACHINERY_FRAMES: usize = 40;

/// The first line of every crash report.
const REPORT_TITLE: &str = "Flux crash report";

const MESSAGE: &str = "Message:";

const BACKTRACE: &str = "Backtrace:";

const LOG_LINES: &str = "Log (its last lines before the crash):";

/// The Mac's facts, read once at the start: the log's header and the crash reports (a panic hook
/// shouldn't read them anew).
pub(in crate::app::services::log) static MACHINE: OnceLock<SystemInfo> = OnceLock::new();

/// A panic's report, to the running Flux: offered if Flux survives it.
pub(in crate::app::services::log) static LIVE: OnceLock<mpsc::UnboundedSender<PathBuf>> =
    OnceLock::new();

/// Crash reports written by this run.
static CRASHES: AtomicUsize = AtomicUsize::new(0);

/// The home folder, read at the start: a report says `~` instead (it goes to a public issue).
pub(in crate::app::services::log) static HOME: OnceLock<String> = OnceLock::new();

thread_local! {
    /// This thread's last crash report: a panic that only follows it (unwinding into a function
    /// that can't unwind — Flux quits) completes it instead of a report of its own.
    static LAST_REPORT: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// A crash report that hasn't been offered to the user yet, the newest; it is marked as offered
/// (and so are older ones still waiting: one notice for them all).
pub fn take_unreported_crash() -> Option<Crash> {
    take_unreported_in(&dir())
}

// --- Crash reports ---

pub(in crate::app::services::log) fn set_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // The usual message first (into the log when stderr goes there), then the report.
        previous(info);
        on_panic(info);
    }));
}

/// Writes the crash report of a panic. Nothing here may panic: a panic in the hook aborts without
/// a word; the allocations are bounded (the message, the stack, the log's tail).
pub(in crate::app::services::log) fn on_panic(info: &PanicHookInfo) {
    let now = SystemTime::now();
    let message = clip(info.payload_as_str().unwrap_or("Box<dyn Any>"), MAX_MESSAGE);
    let location = info
        .location()
        .map(|location| {
            format!(
                "{}:{}:{}",
                location.file(),
                location.line(),
                location.column()
            )
        })
        .unwrap_or_default();
    // Unwinding reached a function that can't unwind (gpui's callbacks from macOS are such): the
    // runtime panics again and ends Flux. That belongs to this thread's report.
    if follows_a_panic(message) {
        let last = LAST_REPORT
            .try_with(|last| last.try_borrow().ok().and_then(|last| last.clone()))
            .ok()
            .flatten();
        if let Some(report) = last {
            if let Ok(mut file) = OpenOptions::new().append(true).open(&report) {
                let _ = write!(file, "\nThen: {message} ({location}): Flux quit.\n");
            }
            return;
        }
    }
    if CRASHES.fetch_add(1, Ordering::Relaxed) >= MAX_CRASHES_PER_RUN {
        return;
    }
    let Some(dir) = DIR.get() else {
        return;
    };
    let machine = MACHINE.get().cloned().unwrap_or_default();
    let home = HOME.get().map_or("", String::as_str);
    let thread = std::thread::current();
    let crash = Crash {
        message: tilde(message, home),
        location: tilde(&location, home),
        thread: thread
            .name()
            .map_or_else(|| format!("{:?}", thread.id()), str::to_string),
        backtrace: tilde(
            &trim_backtrace(&Backtrace::force_capture().to_string()),
            home,
        ),
        version: machine.version.clone(),
        time: report_time(now),
        file: PathBuf::new(),
    };
    let tail = SINK
        .get()
        .map(|sink| tilde(&log_tail(&sink.path), home))
        .unwrap_or_default();
    let Some(path) = write_report(dir, now, &report_text(&crash, &machine, &tail)) else {
        return;
    };
    let _ = LAST_REPORT.try_with(|last| {
        if let Ok(mut last) = last.try_borrow_mut() {
            *last = Some(path.clone());
        }
    });
    write_line_in_panic(&line(
        now,
        Level::Error,
        "flux",
        format_args!(
            "panicked on {} at {}: {} — crash report: {}",
            crash.thread,
            crash.location,
            first_line(&crash.message),
            path.display()
        ),
    ));
    if let Some(live) = LIVE.get() {
        let _ = live.unbounded_send(path);
    }
}

/// The runtime's panic after a panic: a function that can't unwind was reached, or a destructor
/// panicked while unwinding.
pub(in crate::app::services::log) fn follows_a_panic(message: &str) -> bool {
    message.starts_with("panic in a function that cannot unwind")
        || message.starts_with("panic in a destructor during cleanup")
}

/// `/Users/name/…` → `~/…`: the user's name stays out of a report meant for a public issue.
pub(in crate::app::services::log) fn tilde(text: &str, home: &str) -> String {
    if home.len() < 2 {
        return text.to_string();
    }
    text.replace(&format!("{home}/"), "~/")
}

/// At most `max` bytes of `text`, cut at a character's boundary.
pub(in crate::app::services::log) fn clip(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

pub(in crate::app::services::log) fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

/// The stack without its top: the frames of the backtrace's capture, this hook and the panic's
/// machinery, down to where the panic happened. Frames keep their numbers; past [`MAX_BACKTRACE`]
/// the rest is cut.
pub(in crate::app::services::log) fn trim_backtrace(text: &str) -> String {
    // A frame: "  12: name" and its "at file:line" lines.
    let mut frames: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        let frame_name = trimmed
            .split_once(": ")
            .filter(|(number, _)| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
            .map(|(_, name)| name.to_string());
        match (frame_name, frames.last_mut()) {
            (Some(name), _) => frames.push((name, format!("{line}\n"))),
            (None, Some((_, block))) => {
                block.push_str(line);
                block.push('\n');
            }
            (None, None) => frames.push((String::new(), format!("{line}\n"))),
        }
    }
    // The machinery is the top of the stack, up to the frame that panicked; the frames under
    // that one (a thread's start, `catch_unwind`) stay, whatever they are.
    let mut skip = frames
        .iter()
        .take(MACHINERY_FRAMES)
        .take_while(|(name, _)| is_machinery(name))
        .count();
    if skip == frames.len() {
        skip = 0;
    }
    let mut trimmed = String::new();
    for (_, block) in &frames[skip..] {
        if trimmed.len() + block.len() > MAX_BACKTRACE {
            trimmed.push_str("   …\n");
            break;
        }
        trimmed.push_str(block);
    }
    let trimmed = trimmed.trim_end().to_string();
    if trimmed.is_empty() {
        clip(text, MAX_BACKTRACE).trim_end().to_string()
    } else {
        trimmed
    }
}

/// A frame of the backtrace's capture, this hook or the panic's machinery: `std::panicking::…`,
/// `<std::backtrace::Backtrace>::create` (an inherent method is named in angle brackets).
fn is_machinery(frame: &str) -> bool {
    const PREFIXES: [&str; 11] = [
        "std::backtrace",
        "std::panicking",
        "std::sys::backtrace::__rust_end_short_backtrace",
        "core::panicking",
        "core::result::unwrap_failed",
        "core::option::unwrap_failed",
        "core::option::expect_failed",
        "rust_begin_unwind",
        "__rustc::rust_begin_unwind",
        "flux::app::log::on_panic",
        "flux::app::log::set_panic_hook",
    ];
    // The hook itself is a boxed closure: `<alloc::boxed::Box<dyn Fn(&PanicHookInfo)…>>::call`.
    if frame.starts_with("<alloc::boxed::Box<") && frame.contains("PanicHookInfo") {
        return true;
    }
    let name = frame.strip_prefix('<').unwrap_or(frame);
    PREFIXES.iter().any(|prefix| name.starts_with(prefix))
}

/// The last lines of the log: up to [`LOG_TAIL`] bytes, from a line's start.
pub(in crate::app::services::log) fn log_tail(path: &Path) -> String {
    let Ok(mut file) = File::open(path) else {
        return String::new();
    };
    let length = file.metadata().map_or(0, |metadata| metadata.len());
    let start = length.saturating_sub(LOG_TAIL);
    if file.seek(SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    let mut bytes = Vec::with_capacity((length - start) as usize);
    if file.take(LOG_TAIL).read_to_end(&mut bytes).is_err() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let text = match (start > 0, text.find('\n')) {
        (true, Some(newline)) => &text[newline + 1..],
        _ => &text[..],
    };
    text.trim_end().to_string()
}

/// The report's text: the facts as `Key: value`, then the sections — the message and the log's
/// lines indented, the stack as Rust prints it.
pub(in crate::app::services::log) fn report_text(
    crash: &Crash,
    machine: &SystemInfo,
    log_tail: &str,
) -> String {
    let mut text = format!("{REPORT_TITLE}\n\n");
    for (key, value) in [
        ("Time", &crash.time),
        ("Version", &crash.version),
        (crate::app::feedback::SYSTEM_NAME, &machine.macos),
        ("Hardware", &machine.hardware),
        ("Thread", &crash.thread),
        ("Location", &crash.location),
    ] {
        text.push_str(&format!("{key}: {value}\n"));
    }
    text.push_str(&format!("\n{MESSAGE}\n{}\n", indent(&crash.message)));
    text.push_str(&format!("\n{BACKTRACE}\n{}\n", crash.backtrace));
    if !log_tail.is_empty() {
        text.push_str(&format!("\n{LOG_LINES}\n{}\n", indent(log_tail)));
    }
    text
}

fn indent(text: &str) -> String {
    text.lines()
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A report written by [`report_text`] (the log's lines and what followed aren't kept).
pub(in crate::app::services::log) fn parse_report(text: &str, file: PathBuf) -> Option<Crash> {
    let mut lines = text.lines();
    if lines.next()? != REPORT_TITLE {
        return None;
    }
    let mut crash = Crash {
        file,
        ..Crash::default()
    };
    let mut section: Option<&str> = None;
    let mut message: Vec<&str> = Vec::new();
    let mut backtrace: Vec<&str> = Vec::new();
    for line in lines {
        if [MESSAGE, BACKTRACE, LOG_LINES].contains(&line) {
            section = Some(line);
            continue;
        }
        if line.starts_with("Then: ") {
            section = None;
            continue;
        }
        match section {
            None => {
                let Some((key, value)) = line.split_once(": ") else {
                    continue;
                };
                let value = value.to_string();
                match key {
                    "Time" => crash.time = value,
                    "Version" => crash.version = value,
                    "Thread" => crash.thread = value,
                    "Location" => crash.location = value,
                    _ => {}
                }
            }
            Some(MESSAGE) => message.push(line.strip_prefix("    ").unwrap_or(line)),
            Some(BACKTRACE) => backtrace.push(line),
            _ => {}
        }
    }
    crash.message = message.join("\n").trim_end().to_string();
    crash.backtrace = backtrace.join("\n").trim_end().to_string();
    Some(crash)
}

pub(in crate::app::services::log) fn read_report(path: &Path) -> Option<Crash> {
    parse_report(&fs::read_to_string(path).ok()?, path.to_path_buf())
}

/// `crash-<time>.txt` (with `-1`, `-2`… when that second has one already), never overwritten.
pub(in crate::app::services::log) fn write_report(
    dir: &Path,
    at: SystemTime,
    text: &str,
) -> Option<PathBuf> {
    let stamp = file_stamp(at);
    for n in 0..100 {
        let name = match n {
            0 => format!("crash-{stamp}.txt"),
            n => format!("crash-{stamp}-{n}.txt"),
        };
        let path = dir.join(name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => return file.write_all(text.as_bytes()).ok().map(|()| path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(_) => return None,
        }
    }
    None
}

/// The crash reports kept beside the log, newest first, each with the time it was written.
pub fn kept_crashes() -> Vec<(SystemTime, PathBuf)> {
    let written = |path: &PathBuf| fs::metadata(path).and_then(|file| file.modified());
    crash_reports(&dir())
        .into_iter()
        .map(|path| (written(&path).unwrap_or(UNIX_EPOCH), path))
        .collect()
}

/// The folder's crash reports, newest first.
pub(in crate::app::services::log) fn crash_reports(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut reports: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with("crash-") && name.ends_with(".txt")
        })
        .map(|entry| {
            let changed = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .unwrap_or(UNIX_EPOCH);
            (changed, entry.path())
        })
        .collect();
    reports.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    reports.into_iter().map(|(_, path)| path).collect()
}

/// The hidden marker of an offered report: `.crash-<time>.txt.offered`.
pub(in crate::app::services::log) fn offered_marker(report: &Path) -> PathBuf {
    let name = report.file_name().unwrap_or_default().to_string_lossy();
    report.with_file_name(format!(".{name}.offered"))
}

/// Marks a report as offered; `false` if it already was (by this Flux or another one).
pub(in crate::app::services::log) fn mark_offered(report: &Path) -> bool {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(offered_marker(report))
        .is_ok()
}

pub(in crate::app::services::log) fn take_unreported_in(dir: &Path) -> Option<Crash> {
    let mut newest = None;
    for report in crash_reports(dir) {
        if mark_offered(&report) && newest.is_none() {
            newest = Some(report);
        }
    }
    read_report(&newest?)
}

/// Keeps the newest `keep` reports; the markers of the gone ones go too.
pub(in crate::app::services::log) fn prune_crashes(dir: &Path, keep: usize) {
    let reports = crash_reports(dir);
    for report in reports.iter().skip(keep) {
        let _ = fs::remove_file(report);
        let _ = fs::remove_file(offered_marker(report));
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let report = name
            .strip_prefix('.')
            .and_then(|name| name.strip_suffix(".offered"));
        if let Some(report) = report
            && !dir.join(report).exists()
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

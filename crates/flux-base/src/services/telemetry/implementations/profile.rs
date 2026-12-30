use super::super::*;
use std::sync::{LazyLock, Mutex};

pub(super) static UPDATED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static ENV: LazyLock<Mutex<EnvironmentProfile>> = LazyLock::new(Default::default);
static UI: Mutex<(UiLocale, u16, ThemeMode, u16, u8)> =
    Mutex::new((UiLocale::Other, 100, ThemeMode::Dark, 100, 1));
pub(super) fn environment() -> EnvironmentProfile {
    ENV.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
pub fn update_environment(update: EnvironmentUpdate) {
    apply(&mut ENV.lock().unwrap_or_else(|e| e.into_inner()), update)
}
fn apply(env: &mut EnvironmentProfile, u: EnvironmentUpdate) {
    env.has_claude_cli = u.has_claude_cli.unwrap_or(env.has_claude_cli);
    env.has_codex_cli = u.has_codex_cli.unwrap_or(env.has_codex_cli);
    env.has_agy_cli = u.has_agy_cli.unwrap_or(env.has_agy_cli);
    // Individual CLI probes can finish after a settings change and only report positives.
    // The Settings observer supplies the current value across all agents.
    if u.has_claude_cli.is_none() && u.has_codex_cli.is_none() && u.has_agy_cli.is_none() {
        env.uses_proxy = u.uses_proxy.unwrap_or(env.uses_proxy);
    }
    env.project_files_bucket = u.project_files_bucket.or(env.project_files_bucket);
    if let Some(count) = u.concurrent_agents_max
        && (env.concurrent_agents_max as u8) < count as u8
    {
        env.concurrent_agents_max = count;
    }
    if let Some(mut ids) = u.official_plugins {
        ids.sort_unstable();
        ids.dedup();
        let n = ids.len();
        ids.retain(|id| is_official_plugin_id(id));
        env.custom_plugins_bucket = match n - ids.len() {
            0 => CustomPluginsBucket::Zero,
            1..=2 => CustomPluginsBucket::OneToTwo,
            _ => CustomPluginsBucket::ThreePlus,
        };
        ids.truncate(32);
        env.official_plugins = ids;
    }
    if let Some(bucket) = u.custom_plugins_bucket {
        env.custom_plugins_bucket = bucket
    }
}
pub fn update_system_ui(
    locale: UiLocale,
    scale: u16,
    theme: ThemeMode,
    display: u16,
    monitors: u8,
) {
    *UI.lock().unwrap_or_else(|e| e.into_inner()) = (locale, scale, theme, display, monitors);
}
pub(super) fn system() -> SystemProfile {
    let (ui_locale, scale, theme_mode, display, monitors) =
        *UI.lock().unwrap_or_else(|e| e.into_inner());
    let (os_major, ram, minutes) = platform();
    let exe = std::env::current_exe().unwrap_or_default();
    let install_source = if UPDATED.load(std::sync::atomic::Ordering::Relaxed) {
        InstallSource::Updater
    } else if exe.starts_with("/Applications") || exe.starts_with("/Volumes") {
        InstallSource::Dmg
    } else if cfg!(windows) && exe.with_file_name("unins000.exe").is_file() {
        InstallSource::InstallerExe
    } else if exe.components().any(|c| c.as_os_str() == "Downloads") {
        InstallSource::Zip
    } else {
        InstallSource::Unknown
    };
    SystemProfile {
        os: if cfg!(windows) {
            OperatingSystem::Windows
        } else if cfg!(target_os = "macos") {
            OperatingSystem::Macos
        } else {
            OperatingSystem::Linux
        },
        os_major,
        arch: if cfg!(target_arch = "aarch64") {
            Arch::Aarch64
        } else {
            Arch::X86_64
        },
        ram_bucket: match ram >> 30 {
            0..=8 => RamBucket::Le8Gb,
            9..=16 => RamBucket::Gb16,
            17..=32 => RamBucket::Gb24To32,
            33..=64 => RamBucket::Gb48To64,
            _ => RamBucket::Ge96Gb,
        },
        cpu_cores_bucket: match std::thread::available_parallelism().map_or(1, usize::from) {
            0..=4 => CpuCoresBucket::Le4,
            5..=8 => CpuCoresBucket::C6To8,
            9..=12 => CpuCoresBucket::C10To12,
            _ => CpuCoresBucket::Ge14,
        },
        display_scale: match display {
            0..=100 => DisplayScale::X1,
            101..=150 => DisplayScale::X125To15,
            151..=200 => DisplayScale::X2,
            _ => DisplayScale::Gt2,
        },
        monitors_bucket: match monitors {
            0 | 1 => MonitorsBucket::One,
            2 => MonitorsBucket::Two,
            _ => MonitorsBucket::ThreePlus,
        },
        ui_locale,
        theme_mode,
        ui_scale_bucket: match scale {
            0..=99 => UiScaleBucket::Lt100,
            100 => UiScaleBucket::Pct100,
            101..=149 => UiScaleBucket::Pct110To125,
            _ => UiScaleBucket::Ge150,
        },
        tz_bucket: match minutes {
            180 => TzBucket::UtcPlus3,
            0..=120 => TzBucket::Utc0To2,
            240..=479 => TzBucket::Utc4To7,
            480..=720 => TzBucket::Utc8To12,
            -480..=-240 => TzBucket::UtcMinus8To4,
            _ => TzBucket::Other,
        },
        install_source,
    }
}

#[cfg(target_os = "macos")]
fn platform() -> (String, u64, i32) {
    use std::ptr::null_mut;
    let mut bytes = [0u8; 64];
    let mut ram = 0u64;
    // SAFETY: sysctl receives writable buffers with their byte lengths and no new value.
    unsafe {
        libc::sysctlbyname(
            c"kern.osproductversion".as_ptr(),
            bytes.as_mut_ptr().cast(),
            &mut 64,
            null_mut(),
            0,
        );
        libc::sysctlbyname(
            c"hw.memsize".as_ptr(),
            (&raw mut ram).cast(),
            &mut 8,
            null_mut(),
            0,
        );
        let major = bytes
            .split(|&v| v == b'.' || v == 0)
            .next()
            .filter(|v| (1..=4).contains(&v.len()) && v.iter().all(u8::is_ascii_digit))
            .map_or_else(
                || "unknown".into(),
                |v| String::from_utf8_lossy(v).into_owned(),
            );
        let mut tm: libc::tm = std::mem::zeroed();
        let now = libc::time(null_mut());
        libc::localtime_r(&now, &mut tm);
        (major, ram, (tm.tm_gmtoff / 60) as i32)
    }
}

#[cfg(windows)]
fn platform() -> (String, u64, i32) {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut u32) -> i32;
    }
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(info: *mut u64) -> i32;
        fn GetTimeZoneInformation(info: *mut i32) -> u32;
    }
    // SAFETY: buffers match OSVERSIONINFOW, MEMORYSTATUSEX and TIME_ZONE_INFORMATION
    // sizes and alignment. Only documented numeric fields are read.
    unsafe {
        let mut version = [0u32; 69];
        version[0] = 276;
        let major = if RtlGetVersion(version.as_mut_ptr()) != 0 || version[1] != 10 {
            "unknown"
        } else if version[3] >= 22000 {
            "11"
        } else {
            "10"
        };
        let mut mem = [0u64; 8];
        mem[0] = 64;
        GlobalMemoryStatusEx(mem.as_mut_ptr());
        let mut tz = [0i32; 43];
        let minutes = match GetTimeZoneInformation(tz.as_mut_ptr()) {
            0 => -tz[0],
            1 => -tz[0] - tz[21],
            2 => -tz[0] - tz[42],
            _ => 999,
        };
        (major.into(), mem[1], minutes)
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
fn platform() -> (String, u64, i32) {
    ("unknown".into(), 0, 999)
}

pub(super) fn peak() -> Option<EventValue> {
    #[cfg(target_os = "macos")]
    // SAFETY: getrusage writes to a correctly sized local rusage.
    let bytes = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        (libc::getrusage(libc::RUSAGE_SELF, &mut usage) == 0).then_some(usage.ru_maxrss as usize)
    };
    #[cfg(windows)]
    // SAFETY: PROCESS_MEMORY_COUNTERS has two DWORDs followed by eight SIZE_Ts on Win64.
    let bytes = unsafe {
        unsafe extern "system" {
            fn K32GetProcessMemoryInfo(
                process: windows_sys::Win32::Foundation::HANDLE,
                info: *mut u64,
                size: u32,
            ) -> i32;
        }
        let mut counters = [0u64; 9];
        (K32GetProcessMemoryInfo(
            windows_sys::Win32::System::Threading::GetCurrentProcess(),
            counters.as_mut_ptr(),
            72,
        ) != 0)
            .then_some(counters[1] as usize)
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let bytes: Option<usize> = None;
    use EventValue::*;
    Some(match bytes? >> 20 {
        0..=249 => RamLt250mb,
        250..=499 => Ram250To500mb,
        500..=1023 => Ram500mbTo1gb,
        1024..=2048 => Ram1To2gb,
        _ => RamGt2gb,
    })
}

pub(super) fn updated(path: &std::path::Path, version: &str, applied: bool) -> bool {
    let file = path.with_file_name("telemetry-updater-version");
    if applied {
        super::storage::write(&file, version.as_bytes());
        return true;
    }
    super::storage::read(&file, 64).as_deref() == Some(version.as_bytes())
}

pub(super) fn sync_proxy(settings: &crate::settings::Settings) {
    update_environment(EnvironmentUpdate {
        uses_proxy: Some(configured_proxy(settings)),
        ..Default::default()
    });
}

fn configured_proxy(settings: &crate::settings::Settings) -> bool {
    settings
        .agents
        .overrides
        .values()
        .any(|a| matches!(a.proxy, flux_agent::ProxyConfig::Custom(_)))
}

#[test]
fn filters_plugins_and_keeps_high_water_mark() {
    let mut p = EnvironmentProfile::default();
    let ids = ["flux.vue", "secret", "flux.rust", "flux.vue", "flux.fake"];
    apply(
        &mut p,
        EnvironmentUpdate {
            official_plugins: Some(ids.map(str::to_string).to_vec()),
            concurrent_agents_max: Some(ConcurrentAgentsBucket::FivePlus),
            ..Default::default()
        },
    );
    apply(
        &mut p,
        EnvironmentUpdate {
            concurrent_agents_max: Some(ConcurrentAgentsBucket::One),
            ..Default::default()
        },
    );
    assert_eq!(p.official_plugins, ["flux.rust", "flux.vue"]);
    assert_eq!(p.custom_plugins_bucket, CustomPluginsBucket::OneToTwo);
    assert_eq!(p.concurrent_agents_max, ConcurrentAgentsBucket::FivePlus);
}

#[test]
fn project_size_is_unknown_before_scan() -> serde_json::Result<()> {
    let mut p = EnvironmentProfile::default();
    assert!(
        serde_json::to_value(&p)?
            .get("project_files_bucket")
            .is_none()
    );
    apply(
        &mut p,
        EnvironmentUpdate {
            project_files_bucket: Some(ProjectFilesBucket::Lt100),
            ..Default::default()
        },
    );
    assert_eq!(serde_json::to_value(&p)?["project_files_bucket"], "<100");
    Ok(())
}

#[test]
fn updater_marker_is_version_specific() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir(&dir)?;
    let path = dir.join("usage-buffer.json");
    assert!(updated(&path, "0.12.0", true));
    let after = updated(&path, "0.12.0", false);
    assert!(!updated(&path, "0.12.1", false));
    std::fs::remove_dir_all(dir)?;
    assert!(after);
    Ok(())
}

#[test]
fn proxy_can_be_removed() {
    let mut settings = crate::settings::Settings::default();
    let mut p = EnvironmentProfile::default();
    settings
        .agents
        .overrides
        .entry("claude".into())
        .or_default()
        .proxy = flux_agent::ProxyConfig::Custom("http://127.0.0.1".into());
    apply(
        &mut p,
        EnvironmentUpdate {
            uses_proxy: Some(configured_proxy(&settings)),
            ..Default::default()
        },
    );
    assert!(p.uses_proxy);
    settings.agents.overrides.clear();
    apply(
        &mut p,
        EnvironmentUpdate {
            uses_proxy: Some(configured_proxy(&settings)),
            ..Default::default()
        },
    );
    assert!(!p.uses_proxy);
}

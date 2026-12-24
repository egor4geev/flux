use std::sync::OnceLock;

use flux_plugin::registry::PluginSource;
use gpui::{App, Entity};

use crate::agents::{AgentStore, CliState};
use crate::app::model::feedback::{MacFacts, SystemInfo};
use crate::base::theme::Theme;
use crate::base::{agent_registry, settings};
use crate::i18n::{self, trf};
use crate::plugins::{PluginStatus, PluginStore};

/// Flux's version and the commit it is built from: "0.1.0 (ca086c2)"; "0.1.0" for a build outside
/// git.
pub fn build_version() -> String {
    let version = env!("CARGO_PKG_VERSION");
    match env!("FLUX_COMMIT") {
        "" => version.to_string(),
        commit => format!("{version} ({commit})"),
    }
}

/// The system Flux runs on, as its facts are labeled.
pub const SYSTEM_NAME: &str = if cfg!(windows) { "Windows" } else { "macOS" };

/// The facts about this Flux and this Mac that don't need the app: the version, macOS and the
/// processor (the log's header and a crash report, written from a panic hook, take them). Read once.
pub fn machine() -> SystemInfo {
    let mac = mac_facts();
    let mut hardware = mac.processor.clone();
    if let Some(gb) = mac.memory_gb {
        hardware.push_str(&format!(", {gb} GB"));
    }
    SystemInfo {
        version: build_version(),
        macos: mac.system.clone(),
        hardware,
        ..SystemInfo::default()
    }
}

/// The computer as About shows it: the processor and the memory, its unit in the interface
/// language ("Apple M3 Pro, arm64, 36 ГБ").
pub fn computer() -> String {
    let mac = mac_facts();
    match mac.memory_gb {
        Some(gb) => format!("{}, {}", mac.processor, trf("{0} GB", &[&gb])),
        None => mac.processor.clone(),
    }
}

fn mac_facts() -> &'static MacFacts {
    static FACTS: OnceLock<MacFacts> = OnceLock::new();
    FACTS.get_or_init(|| MacFacts {
        system: os::system(),
        processor: os::processor(),
        memory_gb: os::memory_gb(),
    })
}

/// All the facts: [`machine`], the interface language and look, the agents and the plugins — of the active
/// window's stores. A window that is being updated can't be read: from inside one (a click in it) take
/// [`system_info_with`], or defer.
pub fn system_info(cx: &App) -> SystemInfo {
    let stores = crate::workspace::Workspace::workspace_window(cx)
        .and_then(|window| window.read(cx).ok())
        .map(|workspace| (workspace.plugins.clone(), workspace.claude.clone()));
    match stores {
        Some((plugins, agents)) => system_info_with(&plugins, &agents, cx),
        None => with_look(cx),
    }
}

/// [`system_info`] with the plugins and the agents of given stores (a window's own views).
pub fn system_info_with(
    plugins: &Entity<PluginStore>,
    agents: &Entity<AgentStore>,
    cx: &App,
) -> SystemInfo {
    SystemInfo {
        plugins: plugin_list(plugins.read(cx)),
        agents: agent_list(agents.read(cx), cx),
        ..with_look(cx)
    }
}

/// [`machine`] with the interface's language, theme and scale.
fn with_look(cx: &App) -> SystemInfo {
    let scale = (settings::appearance(cx).ui_scale * 100.).round();
    SystemInfo {
        language: i18n::lang_name(i18n::lang()).to_string(),
        look: format!("{}, scale {scale}%", Theme::get(cx).name),
        ..machine()
    }
}

/// The programs of the agents that are on, in the order of Settings.
fn agent_list(store: &AgentStore, cx: &App) -> Vec<(String, String)> {
    agent_registry::enabled_factories(cx)
        .into_iter()
        .map(|factory| {
            let agent = factory.descriptor();
            let state = store.agent_state(agent.id.as_str());
            let state = agent_words(state.map(|state| &state.cli));
            (agent.cli_label.clone(), state)
        })
        .collect()
}

/// An agent's program in a report, in English as the rest of it: the version, or what is wrong. The error's own
/// text stays out: it may name folders.
fn agent_words(state: Option<&CliState>) -> String {
    match state {
        None | Some(CliState::Checking) => "not checked yet".to_string(),
        Some(CliState::Missing) => "not installed".to_string(),
        Some(CliState::SignedOut { version, .. }) => match version {
            Some(version) => format!("{version}, signed out"),
            None => "signed out".to_string(),
        },
        Some(CliState::Ready { version, .. }) => version.clone(),
        Some(CliState::Failed(_)) => "doesn't answer".to_string(),
        Some(CliState::NoGitBash) => "needs Git Bash".to_string(),
    }
}

/// The plugins that aren't built in, sorted by id.
fn plugin_list(store: &PluginStore) -> Vec<(String, String)> {
    let mut plugins: Vec<(String, String)> = store
        .plugins()
        .iter()
        .filter(|plugin| plugin.source() != PluginSource::Bundled)
        .map(|plugin| {
            let mut version = plugin.entry.manifest.version.clone();
            if plugin.source() == PluginSource::Dev {
                version.push_str(", development");
            }
            if plugin.status == PluginStatus::Disabled {
                version.push_str(", disabled");
            }
            (plugin.id().to_string(), version)
        })
        .collect();
    plugins.sort();
    plugins
}

#[cfg(target_os = "macos")]
use mac as os;
#[cfg(not(any(target_os = "macos", windows)))]
use other as os;
#[cfg(windows)]
use win as os;

/// The Mac's facts, from `sysctl`.
#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::CString;

    /// "macOS 26.1 (25B78)"; "macOS" when the system doesn't say.
    pub fn system() -> String {
        let version = sysctl_text("kern.osproductversion");
        let build = sysctl_text("kern.osversion");
        match (version, build) {
            (Some(version), Some(build)) => format!("macOS {version} ({build})"),
            (Some(version), None) => format!("macOS {version}"),
            _ => "macOS".to_string(),
        }
    }

    /// "Apple M3 Pro, arm64"; a Flux for Intel under Rosetta — "…, x86_64 (Rosetta)".
    pub fn processor() -> String {
        let mut parts = Vec::new();
        parts.extend(sysctl_text("machdep.cpu.brand_string"));
        let mut arch = arch().to_string();
        if sysctl_number("sysctl.proc_translated") == Some(1) {
            arch.push_str(" (Rosetta)");
        }
        parts.push(arch);
        parts.join(", ")
    }

    /// The memory in whole gigabytes.
    pub fn memory_gb() -> Option<u64> {
        let bytes = sysctl_number("hw.memsize").filter(|bytes| *bytes > 0)?;
        Some(bytes.div_ceil(1 << 30))
    }

    /// The architecture Flux is built for, as macOS names it: `arm64` (Rust's `aarch64`), `x86_64`.
    pub fn arch() -> &'static str {
        match std::env::consts::ARCH {
            "aarch64" => "arm64",
            other => other,
        }
    }

    /// A string value.
    fn sysctl_text(name: &str) -> Option<String> {
        let bytes = sysctl(name)?;
        let text = String::from_utf8_lossy(&bytes);
        let text = text.trim_end_matches('\0').trim();
        (!text.is_empty()).then(|| text.to_string())
    }

    /// A 32- or 64-bit integer value.
    fn sysctl_number(name: &str) -> Option<u64> {
        let bytes = sysctl(name)?;
        match bytes.len() {
            4 => Some(u32::from_ne_bytes(bytes.try_into().ok()?) as u64),
            8 => Some(u64::from_ne_bytes(bytes.try_into().ok()?)),
            _ => None,
        }
    }

    fn sysctl(name: &str) -> Option<Vec<u8>> {
        let name = CString::new(name).ok()?;
        let mut size: libc::size_t = 0;
        // SAFETY: a NUL-terminated name; a null buffer asks only for the value's size.
        let asked = unsafe {
            libc::sysctlbyname(
                name.as_ptr(),
                std::ptr::null_mut(),
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        if asked != 0 || size == 0 {
            return None;
        }
        let mut buffer = vec![0u8; size];
        // SAFETY: the buffer holds `size` bytes, as the size says; nothing is written to the
        // system (a null new value).
        let read = unsafe {
            libc::sysctlbyname(
                name.as_ptr(),
                buffer.as_mut_ptr().cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        if read != 0 {
            return None;
        }
        buffer.truncate(size);
        Some(buffer)
    }
}

/// Windows' facts: its version from the kernel and the registry, the processor's name from the
/// registry, the memory installed.
#[cfg(windows)]
mod win {
    use windows_sys::Win32::System::Registry::{
        HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
    };

    const CURRENT_VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

    /// "Windows 11 24H2 (26100.4061)"; "Windows" when the system doesn't say.
    pub fn system() -> String {
        use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
        use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
        // SAFETY: the struct is plain data with its size set, as the call requires; it writes
        // into it only. Unlike `GetVersionEx`, it tells the real version to any program.
        let version = unsafe {
            let mut info: OSVERSIONINFOW = std::mem::zeroed();
            info.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
            (RtlGetVersion(&mut info) == 0).then_some(info)
        };
        let Some(version) = version else {
            return "Windows".to_string();
        };
        super::windows_name(
            version.dwMajorVersion,
            version.dwMinorVersion,
            version.dwBuildNumber,
            registry_text(CURRENT_VERSION, "DisplayVersion").as_deref(),
            registry_number(CURRENT_VERSION, "UBR"),
        )
    }

    /// "Snapdragon X Elite – X1E78100 – Qualcomm Oryon CPU, arm64"; a Flux for x64 on an ARM
    /// computer — "…, x64 (emulated)".
    pub fn processor() -> String {
        let mut parts = Vec::new();
        parts.extend(
            registry_text(
                r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
                "ProcessorNameString",
            )
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty()),
        );
        let arch = super::windows_arch(std::env::consts::ARCH);
        let native = native_arch();
        parts.push(match native {
            Some(native) if native != arch => format!("{arch} (emulated)"),
            _ => arch.to_string(),
        });
        parts.join(", ")
    }

    /// The memory installed, in whole gigabytes; what Windows may use when the firmware doesn't
    /// say (a virtual machine).
    pub fn memory_gb() -> Option<u64> {
        use windows_sys::Win32::System::SystemInformation::{
            GetPhysicallyInstalledSystemMemory, GlobalMemoryStatusEx, MEMORYSTATUSEX,
        };
        let mut kilobytes = 0u64;
        // SAFETY: the calls write into the locals only; the status has its size set first.
        let bytes = unsafe {
            if GetPhysicallyInstalledSystemMemory(&mut kilobytes) != 0 && kilobytes > 0 {
                kilobytes * 1024
            } else {
                let mut status: MEMORYSTATUSEX = std::mem::zeroed();
                status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
                if GlobalMemoryStatusEx(&mut status) == 0 {
                    return None;
                }
                status.ullTotalPhys
            }
        };
        (bytes > 0).then(|| bytes.div_ceil(1 << 30))
    }

    /// The computer's own architecture, as Windows names it: a Flux for x64 runs on ARM too.
    fn native_arch() -> Option<&'static str> {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};
        let (mut process, mut native) = (0u16, 0u16);
        // SAFETY: the pseudo handle of this process needs no closing; the call writes the two
        // machine types.
        let read = unsafe { IsWow64Process2(GetCurrentProcess(), &mut process, &mut native) };
        if read == 0 {
            return None;
        }
        // IMAGE_FILE_MACHINE_*.
        match native {
            0xAA64 => Some("arm64"),
            0x8664 => Some("x64"),
            0x014C => Some("x86"),
            _ => None,
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    /// A string value of HKEY_LOCAL_MACHINE.
    fn registry_text(key: &str, value: &str) -> Option<String> {
        let (key, value) = (wide(key), wide(value));
        let mut buffer = vec![0u16; 256];
        let mut bytes = (buffer.len() * 2) as u32;
        // SAFETY: NUL-terminated names; the call writes at most `bytes` bytes into the buffer,
        // which outlives it, and says how many it wrote.
        let read = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if read != 0 {
            return None;
        }
        buffer.truncate(bytes as usize / 2);
        let text = String::from_utf16_lossy(&buffer);
        let text = text.trim_end_matches('\0').trim();
        (!text.is_empty()).then(|| text.to_string())
    }

    /// A number (DWORD) value of HKEY_LOCAL_MACHINE.
    fn registry_number(key: &str, value: &str) -> Option<u32> {
        let (key, value) = (wide(key), wide(value));
        let mut number = 0u32;
        let mut bytes = 4u32;
        // SAFETY: NUL-terminated names; the call writes one DWORD into `number`.
        let read = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&raw mut number).cast(),
                &mut bytes,
            )
        };
        (read == 0).then_some(number)
    }
}

/// "Windows 11 24H2 (26100.4061)": the name, the feature update, the build and its revision.
/// Windows 11's kernel still says 10.0: its builds start at 22000.
#[cfg(any(windows, test))]
fn windows_name(
    major: u32,
    minor: u32,
    build: u32,
    display_version: Option<&str>,
    revision: Option<u32>,
) -> String {
    let name = match (major, minor) {
        (10, 0) if build >= 22_000 => "11".to_string(),
        (10, 0) => "10".to_string(),
        (major, minor) => format!("{major}.{minor}"),
    };
    let mut text = format!("Windows {name}");
    if let Some(version) = display_version.filter(|version| !version.is_empty()) {
        text.push(' ');
        text.push_str(version);
    }
    match revision {
        Some(revision) => text.push_str(&format!(" ({build}.{revision})")),
        None => text.push_str(&format!(" ({build})")),
    }
    text
}

/// An architecture as Windows names it: `x64`, `arm64` (Rust's `x86_64`, `aarch64`).
#[cfg(any(windows, test))]
fn windows_arch(arch: &str) -> &str {
    match arch {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    }
}

/// Other systems: what Rust knows about them.
#[cfg(not(any(target_os = "macos", windows)))]
mod other {
    pub fn system() -> String {
        std::env::consts::OS.to_string()
    }

    pub fn processor() -> String {
        std::env::consts::ARCH.to_string()
    }

    pub fn memory_gb() -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_is_named_by_its_build() {
        assert_eq!(
            windows_name(10, 0, 26_100, Some("24H2"), Some(4061)),
            "Windows 11 24H2 (26100.4061)"
        );
        assert_eq!(
            windows_name(10, 0, 19_045, Some("22H2"), None),
            "Windows 10 22H2 (19045)"
        );
        assert_eq!(
            windows_name(6, 3, 9600, Some(""), None),
            "Windows 6.3 (9600)"
        );
        assert_eq!(windows_arch("x86_64"), "x64");
        assert_eq!(windows_arch("aarch64"), "arm64");
    }

    #[test]
    fn this_mac_is_described() {
        let machine = machine();
        assert!(machine.version.starts_with(env!("CARGO_PKG_VERSION")));
        assert!(!machine.hardware.is_empty());
        #[cfg(target_os = "macos")]
        {
            assert!(machine.macos.starts_with("macOS "), "{}", machine.macos);
            assert!(
                machine.hardware.contains(mac::arch()),
                "{}",
                machine.hardware
            );
            assert!(
                !machine.hardware.contains("aarch64"),
                "{}",
                machine.hardware
            );
            assert!(machine.hardware.ends_with(" GB"), "{}", machine.hardware);
        }
    }
}

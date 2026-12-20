//! Checking the country, reading the system's country names and watching the network.
//!
//! Stopping an agent's processes when its country is refused.
//!
//! The network's fingerprint: a change of it means checking again.

use flux_agent::region::{self, Location, RouteKey};

use crate::base::model::region_guard::{matches_agent_program, pretend};

#[cfg(target_os = "macos")]
use std::time::Duration;

/// Reads the configured country file or detects the route's location in the background check.
pub(in crate::base) fn detect_country(route: &RouteKey) -> Result<Location, String> {
    if let Some(path) = std::env::var_os("FLUX_REGION_FILE").filter(|path| !path.is_empty()) {
        return pretend(&std::fs::read_to_string(&path).unwrap_or_default());
    }
    #[cfg(feature = "scenario")]
    if std::env::var_os("FLUX_SCENARIO").is_some() {
        return pretend("FI 203.0.113.7");
    }
    region::detect(route)
}

#[cfg(target_os = "macos")]
pub fn country_name(code: &str) -> Option<String> {
    use core_foundation::base::TCFType;
    use core_foundation::string::{CFString, CFStringRef};
    use core_foundation_sys::base::{CFRelease, kCFAllocatorDefault};
    use core_foundation_sys::locale::{
        CFLocaleCopyDisplayNameForPropertyValue, CFLocaleCreate, kCFLocaleCountryCode,
    };

    let code = region::normalize(code)?;
    let language = CFString::new(crate::i18n::lang_code());
    let value = CFString::new(&code);
    // SAFETY: the locale is created and released here; the name comes with the create rule.
    unsafe {
        let locale = CFLocaleCreate(kCFAllocatorDefault, language.as_concrete_TypeRef());
        if locale.is_null() {
            return None;
        }
        let name: CFStringRef = CFLocaleCopyDisplayNameForPropertyValue(
            locale,
            kCFLocaleCountryCode,
            value.as_concrete_TypeRef(),
        );
        CFRelease(locale.cast());
        if name.is_null() {
            return None;
        }
        Some(CFString::wrap_under_create_rule(name).to_string())
    }
}

#[cfg(windows)]
pub fn country_name(code: &str) -> Option<String> {
    use windows_sys::Win32::Globalization::{GEO_FRIENDLYNAME, GetGeoInfoEx};

    let code = region::normalize(code)?;
    let interface = crate::i18n::lang_code();
    let same_language = crate::i18n::system_languages()
        .first()
        .and_then(|tag| tag.split(['-', '_']).next())
        .is_some_and(|primary| primary.eq_ignore_ascii_case(interface));
    if !same_language {
        return None;
    }
    let location: Vec<u16> = code.encode_utf16().chain(Some(0)).collect();
    let mut name = [0u16; 128];
    // SAFETY: a NUL-terminated code; the call writes at most the buffer's length.
    let len = unsafe {
        GetGeoInfoEx(
            location.as_ptr(),
            GEO_FRIENDLYNAME,
            name.as_mut_ptr(),
            name.len() as i32,
        )
    };
    let len = usize::try_from(len).ok().filter(|&len| len > 0)?;
    let name = String::from_utf16_lossy(&name[..len.min(name.len())]);
    let name = name.trim_end_matches('\0').trim();
    (!name.is_empty()).then(|| name.to_string())
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn country_name(_code: &str) -> Option<String> {
    None
}

#[cfg(target_os = "macos")]
pub(in crate::base) fn network_fingerprint() -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::ffi::CStr;
    use std::hash::{Hash, Hasher};

    let mut found: Vec<(String, Vec<u8>)> = Vec::new();
    let mut addresses: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: `getifaddrs` fills a list freed below; each entry is read while the list lives.
    unsafe {
        if libc::getifaddrs(&mut addresses) != 0 {
            return 0;
        }
        let mut entry = addresses;
        while let Some(interface) = entry.as_ref() {
            entry = interface.ifa_next;
            let flags = interface.ifa_flags;
            let up = flags & libc::IFF_UP as u32 != 0 && flags & libc::IFF_LOOPBACK as u32 == 0;
            let Some(address) = interface.ifa_addr.as_ref().filter(|_| up) else {
                continue;
            };
            let size = match i32::from(address.sa_family) {
                libc::AF_INET => std::mem::size_of::<libc::sockaddr_in>(),
                libc::AF_INET6 => std::mem::size_of::<libc::sockaddr_in6>(),
                _ => continue,
            };
            let bytes = std::slice::from_raw_parts(interface.ifa_addr.cast::<u8>(), size);
            let name = CStr::from_ptr(interface.ifa_name)
                .to_string_lossy()
                .into_owned();
            found.push((name, bytes.to_vec()));
        }
        libc::freeifaddrs(addresses);
    }
    found.sort();
    let mut hasher = DefaultHasher::new();
    found.hash(&mut hasher);
    hasher.finish()
}

#[cfg(windows)]
pub(in crate::base) fn network_fingerprint() -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::ffi::CStr;
    use std::hash::{Hash, Hasher};

    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
        GetAdaptersAddresses, IF_TYPE_SOFTWARE_LOOPBACK, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows_sys::Win32::Networking::WinSock::AF_UNSPEC;
    const ERROR_BUFFER_OVERFLOW: u32 = 111;

    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 16 * 1024;
    let mut buffer: Vec<u64> = Vec::new();
    for _ in 0..3 {
        buffer = vec![0; (size as usize).div_ceil(8)];
        // SAFETY: the buffer holds `size` bytes, as `size` says; the call writes the list into it.
        let result = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_UNSPEC),
                flags,
                std::ptr::null(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        match result {
            0 => break,
            ERROR_BUFFER_OVERFLOW => buffer.clear(),
            _ => return 0,
        }
    }
    if buffer.is_empty() {
        return 0;
    }
    let mut found: Vec<(String, Vec<u8>)> = Vec::new();
    let mut adapter = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    // SAFETY: the list and its addresses live in the buffer, which outlives the walk.
    unsafe {
        while let Some(current) = adapter.as_ref() {
            adapter = current.Next;
            if current.OperStatus != IfOperStatusUp || current.IfType == IF_TYPE_SOFTWARE_LOOPBACK {
                continue;
            }
            let name = if current.AdapterName.is_null() {
                String::new()
            } else {
                CStr::from_ptr(current.AdapterName.cast())
                    .to_string_lossy()
                    .into_owned()
            };
            let mut address = current.FirstUnicastAddress;
            while let Some(unicast) = address.as_ref() {
                address = unicast.Next;
                let socket = unicast.Address;
                let Ok(len) = usize::try_from(socket.iSockaddrLength) else {
                    continue;
                };
                if socket.lpSockaddr.is_null() || len == 0 {
                    continue;
                }
                let bytes = std::slice::from_raw_parts(socket.lpSockaddr.cast::<u8>(), len);
                found.push((name.clone(), bytes.to_vec()));
            }
        }
    }
    found.sort();
    let mut hasher = DefaultHasher::new();
    found.hash(&mut hasher);
    hasher.finish()
}

#[cfg(not(any(target_os = "macos", windows)))]
pub(in crate::base) fn network_fingerprint() -> u64 {
    0
}

/// A terminal process gets SIGTERM (it restores the terminal), then SIGKILL after this.
#[cfg(target_os = "macos")]
const TERM_GRACE: Duration = Duration::from_secs(2);

/// Ends every descendant process matching `names` (e.g. `["claude"]` or `["agy"]`) started by this
/// Flux directly or through its terminals: SIGTERM, then SIGKILL after [`TERM_GRACE`].
#[cfg(target_os = "macos")]
pub(in crate::base) fn stop_agent_processes(names: &[String]) {
    let me = std::process::id() as libc::pid_t;
    let found: Vec<libc::pid_t> = processes::all()
        .into_iter()
        .filter(|&pid| {
            pid != me && processes::matches_agent(pid, names) && processes::descends(pid, me)
        })
        .collect();
    if found.is_empty() {
        return;
    }
    log::warn!(
        "country check: stopping {} processes matching {:?}",
        found.len(),
        names
    );
    for &pid in &found {
        // SAFETY: a signal to a descendant process found above.
        unsafe { libc::kill(pid, libc::SIGTERM) };
    }
    std::thread::sleep(TERM_GRACE);
    for &pid in &found {
        if processes::matches_agent(pid, names) && processes::descends(pid, me) {
            // SAFETY: as above; it is still that process.
            unsafe { libc::kill(pid, libc::SIGKILL) };
        }
    }
}

#[cfg(windows)]
pub(in crate::base) fn stop_agent_processes(names: &[String]) {
    use flux_platform::process;

    let me = std::process::id();
    let list = process::list();
    let found: Vec<u32> = process::descendants(&list, me, process::started)
        .into_iter()
        .filter(|&pid| processes::matches_agent(pid, names))
        .collect();
    if found.is_empty() {
        return;
    }
    log::warn!(
        "country check: stopping {} processes matching {:?}",
        found.len(),
        names
    );
    for pid in found {
        process::terminate(pid);
    }
}

#[cfg(windows)]
mod processes {
    pub fn matches_agent(pid: u32, names: &[String]) -> bool {
        let Some(path) = flux_platform::process::executable(pid) else {
            return false;
        };
        super::matches_agent_program(&path.to_string_lossy(), names, || {
            command_line(pid).unwrap_or_default()
        })
    }

    fn command_line(pid: u32) -> Option<String> {
        use windows_sys::Wdk::System::Threading::{
            NtQueryInformationProcess, ProcessCommandLineInformation,
        };
        use windows_sys::Win32::Foundation::{CloseHandle, UNICODE_STRING};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        // SAFETY: the handle is checked before use and closed after.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let mut size = 0u32;
            NtQueryInformationProcess(
                process,
                ProcessCommandLineInformation,
                std::ptr::null_mut(),
                0,
                &mut size,
            );
            let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
            let status = if size == 0 {
                -1
            } else {
                NtQueryInformationProcess(
                    process,
                    ProcessCommandLineInformation,
                    buffer.as_mut_ptr().cast(),
                    size,
                    &mut size,
                )
            };
            CloseHandle(process);
            if status != 0 {
                return None;
            }
            let text = &*buffer.as_ptr().cast::<UNICODE_STRING>();
            if text.Buffer.is_null() {
                return None;
            }
            let chars = std::slice::from_raw_parts(text.Buffer, usize::from(text.Length) / 2);
            Some(String::from_utf16_lossy(chars))
        }
    }
}

#[cfg(target_os = "macos")]
mod processes {
    use std::mem::{MaybeUninit, size_of};

    use libc::{c_int, pid_t};

    pub fn all() -> Vec<pid_t> {
        // SAFETY: a null buffer asks for the count; the second call fills at most the buffer.
        unsafe {
            let count = libc::proc_listallpids(std::ptr::null_mut(), 0);
            if count <= 0 {
                return Vec::new();
            }
            let mut pids: Vec<pid_t> = vec![0; count as usize + 64];
            let bytes = (pids.len() * size_of::<pid_t>()) as c_int;
            let filled = libc::proc_listallpids(pids.as_mut_ptr().cast(), bytes);
            pids.truncate(filled.max(0) as usize);
            pids
        }
    }

    fn parent(pid: pid_t) -> Option<pid_t> {
        let mut info = MaybeUninit::<libc::proc_bsdinfo>::zeroed();
        let size = size_of::<libc::proc_bsdinfo>() as c_int;
        // SAFETY: the kernel writes at most `size` bytes into `info`.
        let written = unsafe {
            libc::proc_pidinfo(
                pid,
                libc::PROC_PIDTBSDINFO,
                0,
                info.as_mut_ptr().cast(),
                size,
            )
        };
        if written != size {
            return None;
        }
        // SAFETY: the whole struct was written.
        Some(unsafe { info.assume_init() }.pbi_ppid as pid_t)
    }

    pub fn descends(pid: pid_t, ancestor: pid_t) -> bool {
        let mut current = pid;
        for _ in 0..64 {
            match parent(current) {
                Some(parent) if parent == ancestor => return true,
                Some(parent) if parent > 1 => current = parent,
                _ => return false,
            }
        }
        false
    }

    pub fn matches_agent(pid: pid_t, names: &[String]) -> bool {
        let Some(path) = executable(pid) else {
            return false;
        };
        super::matches_agent_program(&path, names, || arguments(pid))
    }

    fn executable(pid: pid_t) -> Option<String> {
        let mut path = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: the buffer outlives the call and its size is passed along.
        let len = unsafe { libc::proc_pidpath(pid, path.as_mut_ptr().cast(), path.len() as u32) };
        if len <= 0 {
            return None;
        }
        path.truncate(len as usize);
        String::from_utf8(path).ok()
    }

    fn arguments(pid: pid_t) -> String {
        let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
        let mut size: libc::size_t = 0;
        // SAFETY: first call asks for size, second fills at most `size` bytes.
        unsafe {
            if libc::sysctl(
                mib.as_mut_ptr(),
                3,
                std::ptr::null_mut(),
                &mut size,
                std::ptr::null_mut(),
                0,
            ) != 0
            {
                return String::new();
            }
            let mut buffer = vec![0u8; size];
            if libc::sysctl(
                mib.as_mut_ptr(),
                3,
                buffer.as_mut_ptr().cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            ) != 0
            {
                return String::new();
            }
            buffer.truncate(size);
            String::from_utf8_lossy(&buffer).replace('\0', " ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    use crate::base::model::region_guard::country_label;

    #[cfg(target_os = "macos")]
    #[test]
    fn countries_have_names() {
        assert_eq!(country_name("FI").as_deref(), Some("Finland"));
        assert_eq!(country_name("XX"), None);
        assert_eq!(country_label("FI"), "Finland (FI)");
    }

    #[test]
    fn the_network_has_a_fingerprint() {
        assert_eq!(network_fingerprint(), network_fingerprint());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn this_process_descends_from_its_parent() {
        let me = std::process::id() as libc::pid_t;
        // SAFETY: reads this process's parent id.
        let parent = unsafe { libc::getppid() };
        assert!(processes::descends(me, parent));
        assert!(!processes::descends(parent, me));
        assert!(!processes::matches_agent(me, &["claude".into()]));
    }
}

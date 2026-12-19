//! The network's fingerprint: a change of it means checking again.

#[cfg(target_os = "macos")]
pub(in crate::base::model::region_guard) fn network_fingerprint() -> u64 {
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
pub(in crate::base::model::region_guard) fn network_fingerprint() -> u64 {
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
pub(in crate::base::model::region_guard) fn network_fingerprint() -> u64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_network_has_a_fingerprint() {
        assert_eq!(network_fingerprint(), network_fingerprint());
    }
}

//! The vault's key: the cipher built from it and its file on disk (plain on unix, sealed with
//! DPAPI on Windows).

use ring::aead::{CHACHA20_POLY1305, LessSafeKey, UnboundKey};

pub(in crate::services::storage) const KEY_LEN: usize = 32;

pub(in crate::services::storage) type Key = [u8; KEY_LEN];

pub(in crate::services::storage) fn cipher(key: &Key) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, key).expect("32-byte key"))
}

#[cfg(not(windows))]
pub(in crate::services::storage) mod key_file {
    use super::Key;

    pub fn encode(key: &Key) -> Option<Vec<u8>> {
        Some(key.to_vec())
    }

    pub fn decode(bytes: Vec<u8>) -> Option<Key> {
        bytes.try_into().ok()
    }
}

#[cfg(windows)]
pub(in crate::services::storage) mod key_file {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    use super::Key;

    const ENTROPY: &[u8] = b"Flux flow encrypted state key";

    pub fn encode(key: &Key) -> Option<Vec<u8>> {
        let mut sealed = CRYPT_INTEGER_BLOB::default();
        // SAFETY: input blobs point to live slices DPAPI only reads; DPAPI allocates `sealed`.
        let done = unsafe {
            CryptProtectData(
                &blob(key),
                std::ptr::null(),
                &blob(ENTROPY),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut sealed,
            )
        };
        (done != 0).then(|| take(sealed))
    }

    pub fn decode(bytes: Vec<u8>) -> Option<Key> {
        let mut plain = CRYPT_INTEGER_BLOB::default();
        // SAFETY: same as `encode`.
        let done = unsafe {
            CryptUnprotectData(
                &blob(&bytes),
                std::ptr::null_mut(),
                &blob(ENTROPY),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut plain,
            )
        };
        if done == 0 {
            return None;
        }
        let mut plain = take(plain);
        let key = plain.as_slice().try_into().ok();
        plain.fill(0);
        key
    }

    fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: bytes.len() as u32,
            pbData: bytes.as_ptr().cast_mut(),
        }
    }

    fn take(blob: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        // SAFETY: on success DPAPI returns `cbData` bytes at `pbData` allocated with `LocalAlloc`.
        unsafe {
            let bytes = std::slice::from_raw_parts(blob.pbData, blob.cbData as usize).to_vec();
            LocalFree(blob.pbData.cast());
            bytes
        }
    }
}

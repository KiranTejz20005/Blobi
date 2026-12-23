//! Encrypted on-disk cache for `license-dpapi-cache.dat`.
//!
//! The Electron build wrote this file with `safeStorage.encryptString`, which on
//! Windows is Chromium's os_crypt: `"v10" + 12-byte nonce + AES-256-GCM(ciphertext+tag)`,
//! with the AES key stored DPAPI-wrapped in `<userData>\Local State`
//! (`os_crypt.encrypted_key`, base64 of `"DPAPI" + blob`). We read and write that
//! same format so an in-place upgrade keeps the cache (and a rollback to Electron
//! still reads it). When no `Local State` key exists we fall back to a raw
//! `CryptProtectData` blob, and when DPAPI itself is unavailable (non-Windows
//! dev builds) to plain UTF-8, matching the TS dev fallback.

use std::path::Path;

#[cfg(windows)]
mod win {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
    };

    pub fn protect(data: &[u8]) -> Option<Vec<u8>> {
        unsafe {
            let input = CRYPT_INTEGER_BLOB {
                cbData: data.len() as u32,
                pbData: data.as_ptr() as *mut u8,
            };
            let mut out = CRYPT_INTEGER_BLOB::default();
            CryptProtectData(&input, None, None, None, None, 0, &mut out).ok()?;
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(Some(HLOCAL(out.pbData as *mut _)));
            Some(v)
        }
    }

    pub fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
        unsafe {
            let input = CRYPT_INTEGER_BLOB {
                cbData: data.len() as u32,
                pbData: data.as_ptr() as *mut u8,
            };
            let mut out = CRYPT_INTEGER_BLOB::default();
            CryptUnprotectData(&input, None, None, None, None, 0, &mut out).ok()?;
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(Some(HLOCAL(out.pbData as *mut _)));
            Some(v)
        }
    }
}

/// Whether DPAPI is available (`safeStorage.isEncryptionAvailable()`).
pub fn available() -> bool {
    cfg!(windows)
}

#[cfg(windows)]
pub fn protect(data: &[u8]) -> Option<Vec<u8>> {
    win::protect(data)
}
#[cfg(windows)]
pub fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
    win::unprotect(data)
}
#[cfg(not(windows))]
pub fn protect(_: &[u8]) -> Option<Vec<u8>> {
    None
}
#[cfg(not(windows))]
pub fn unprotect(_: &[u8]) -> Option<Vec<u8>> {
    None
}

/// The os_crypt AES key from `<user_data>\Local State`, DPAPI-unwrapped.
fn os_crypt_key(user_data: &Path) -> Option<Vec<u8>> {
    use base64::Engine;
    let text = std::fs::read_to_string(user_data.join("Local State")).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let b64 = json.get("os_crypt")?.get("encrypted_key")?.as_str()?;
    let raw = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    let blob = raw.strip_prefix(b"DPAPI")?;
    let key = unprotect(blob)?;
    (key.len() == 32).then_some(key)
}

fn aes_gcm_decrypt(key: &[u8], nonce: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    use aes_gcm::aead::{Aead, KeyInit};
    use aes_gcm::{Aes256Gcm, Nonce};
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    let nonce = Nonce::try_from(nonce).ok()?;
    cipher.decrypt(&nonce, data).ok()
}

fn aes_gcm_encrypt(key: &[u8], nonce: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    use aes_gcm::aead::{Aead, KeyInit};
    use aes_gcm::{Aes256Gcm, Nonce};
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    let nonce = Nonce::try_from(nonce).ok()?;
    cipher.encrypt(&nonce, data).ok()
}

/// `safeStorage.decryptString`, or the plain-UTF-8 dev fallback when encryption is unavailable.
pub fn decrypt_string(user_data: &Path, bytes: &[u8]) -> Result<String, String> {
    if !available() {
        return String::from_utf8(bytes.to_vec()).map_err(|e| e.to_string());
    }
    let plain = if let Some(rest) = bytes.strip_prefix(b"v10") {
        if rest.len() < 12 + 16 {
            return Err("short ciphertext".into());
        }
        let key = os_crypt_key(user_data).ok_or("no os_crypt key")?;
        aes_gcm_decrypt(&key, &rest[..12], &rest[12..]).ok_or("decrypt failed")?
    } else {
        unprotect(bytes).ok_or("DPAPI unprotect failed")?
    };
    String::from_utf8(plain).map_err(|e| e.to_string())
}

/// `safeStorage.encryptString`, or plain UTF-8 when encryption is unavailable.
pub fn encrypt_string(user_data: &Path, text: &str) -> Result<Vec<u8>, String> {
    if !available() {
        return Ok(text.as_bytes().to_vec());
    }
    if let Some(key) = os_crypt_key(user_data) {
        let nonce: [u8; 12] = uuid::Uuid::new_v4().as_bytes()[..12].try_into().unwrap();
        if let Some(ct) = aes_gcm_encrypt(&key, &nonce, text.as_bytes()) {
            let mut out = b"v10".to_vec();
            out.extend_from_slice(&nonce);
            out.extend_from_slice(&ct);
            return Ok(out);
        }
    }
    protect(text.as_bytes()).ok_or_else(|| "DPAPI protect failed".to_string())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn raw_dpapi_round_trip() {
        let dir = std::env::temp_dir().join(format!("blobi-dpapi-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let enc = encrypt_string(&dir, r#"{"plan":"pro_lifetime"}"#).unwrap();
        assert_ne!(enc, br#"{"plan":"pro_lifetime"}"#);
        assert_eq!(
            decrypt_string(&dir, &enc).unwrap(),
            r#"{"plan":"pro_lifetime"}"#
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn v10_round_trip_with_local_state_key() {
        use base64::Engine;
        let dir = std::env::temp_dir().join(format!("blobi-dpapi-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let key = [7u8; 32];
        let mut wrapped = b"DPAPI".to_vec();
        wrapped.extend(protect(&key).unwrap());
        let b64 = base64::engine::general_purpose::STANDARD.encode(wrapped);
        std::fs::write(
            dir.join("Local State"),
            format!(r#"{{"os_crypt":{{"encrypted_key":"{b64}"}}}}"#),
        )
        .unwrap();
        let enc = encrypt_string(&dir, "hello").unwrap();
        assert_eq!(&enc[..3], b"v10");
        assert_eq!(decrypt_string(&dir, &enc).unwrap(), "hello");
        let _ = std::fs::remove_dir_all(dir);
    }
}

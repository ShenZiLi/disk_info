//! The only place in the app that reads/writes the Windows credential vault.
use super::{endpoint, Config};
use sha2::{Digest, Sha256};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_NOT_FOUND},
    Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    },
};

fn target(c: &Config) -> Result<Vec<u16>, String> {
    // Key rotation / model changes do not affect identity. A changed destination does.
    let scope = format!("{}\n{}\n{}", c.vendor, c.protocol, endpoint(c)?);
    let name = format!("DiskLens/AI/{:x}", Sha256::digest(scope.as_bytes()));
    Ok(name.encode_utf16().chain([0]).collect())
}

pub(super) fn read(c: &Config) -> Result<Option<String>, String> {
    let name = target(c)?;
    let mut p = std::ptr::null_mut();
    // SAFETY: name is NUL-terminated, p is an out pointer; the blob belongs to the
    // returned allocation. Copy the bounded bytes before freeing it exactly once.
    unsafe {
        if CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) == 0 {
            return if GetLastError() == ERROR_NOT_FOUND {
                Ok(None)
            } else {
                Err("无法读取 Windows 凭据管理器。".into())
            };
        }
        let blob = (*p).CredentialBlob;
        let len = (*p).CredentialBlobSize as usize;
        let data = if blob.is_null() || len == 0 {
            Vec::new()
        } else {
            std::slice::from_raw_parts(blob, len).to_vec()
        };
        CredFree(p.cast());
        String::from_utf8(data)
            .map(Some)
            .map_err(|_| "密钥格式无效，请重新保存。".into())
    }
}

pub(super) fn write(c: &Config, key: &str) -> Result<(), String> {
    let mut name = target(c)?;
    if key.is_empty() {
        // SAFETY: name points to a NUL-terminated UTF-16 string for the entire call.
        unsafe {
            if CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) == 0
                && GetLastError() != ERROR_NOT_FOUND
            {
                return Err("删除 Windows 凭据失败。".into());
            }
        }
        return Ok(());
    }
    let mut user: Vec<u16> = "DiskLens\0".encode_utf16().collect();
    let mut bytes = key.as_bytes().to_vec();
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: name.as_mut_ptr(),
        UserName: user.as_mut_ptr(),
        CredentialBlob: bytes.as_mut_ptr(),
        CredentialBlobSize: bytes.len() as u32,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: all pointers reference live buffers and the explicit length matches bytes.
    if unsafe { CredWriteW(&credential, 0) } == 0 {
        return Err("保存密钥失败，请检查 Windows 凭据管理器。".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn credential_scope_includes_service_protocol_and_address_not_model() {
        let mut c = Config {
            vendor: "test".into(),
            protocol: "chat".into(),
            endpoint: "https://example.org/v1/".into(),
            model: "a".into(),
            include_speed: false,
        };
        let first = target(&c).unwrap();
        c.model = "b".into();
        c.endpoint.pop();
        assert_eq!(first, target(&c).unwrap());
        c.protocol = "responses".into();
        assert_ne!(first, target(&c).unwrap());
        c.protocol = "chat".into();
        c.endpoint.push_str("/tenant");
        assert_ne!(first, target(&c).unwrap());
    }
}

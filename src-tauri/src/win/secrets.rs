//! API keys, kept by the Windows Credential Manager: encrypted for this Windows
//! user, and never in a file of Lilo's.

use ::windows::core::{HSTRING, PWSTR};
use ::windows::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
};

fn place(name: &str) -> HSTRING {
    HSTRING::from(if cfg!(test) { format!("Lilo test/{name}") } else { format!("Lilo/{name}") })
}

pub fn read(name: &str) -> Option<String> {
    let mut found = std::ptr::null_mut::<CREDENTIALW>();
    // SAFETY: Windows fills `found` when it succeeds, and it is freed once.
    unsafe {
        CredReadW(&place(name), CRED_TYPE_GENERIC, None, &mut found).ok()?;
        let entry = &*found;
        let bytes = if entry.CredentialBlob.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(entry.CredentialBlob, entry.CredentialBlobSize as usize).to_vec()
        };
        CredFree(found.cast());
        String::from_utf8(bytes).ok().filter(|key| !key.is_empty())
    }
}

/// An empty value forgets the key.
pub fn save(name: &str, value: &str) -> Result<(), String> {
    let mut target = place(name).to_vec();
    target.push(0);
    if value.is_empty() {
        // SAFETY: plain call. Failing means there was nothing to forget.
        let _ = unsafe { CredDeleteW(&place(name), CRED_TYPE_GENERIC, None) };
        return Ok(());
    }
    let mut bytes = value.as_bytes().to_vec();
    let entry = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        CredentialBlobSize: bytes.len() as u32,
        CredentialBlob: bytes.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: `target` and `bytes` outlive the call, which copies them.
    unsafe { CredWriteW(&entry, 0) }.map_err(|e| e.message())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_key_is_kept_and_forgotten() {
        let name = format!("coba-{}", std::process::id());
        assert_eq!(super::read(&name), None);
        super::save(&name, "rahasia").unwrap();
        assert_eq!(super::read(&name).as_deref(), Some("rahasia"));
        super::save(&name, "").unwrap();
        assert_eq!(super::read(&name), None);
    }
}

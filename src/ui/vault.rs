//! Store the full proxy profile in the current user's Windows credential vault.
use super::settings::Network;
use anyhow::{ensure, Result};
use std::io;
use windows_sys::Win32::{Foundation::ERROR_NOT_FOUND, Security::Credentials::*};

const PROFILE: &str = "Sonora/Network/v1";
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub(super) fn restore() -> Result<Network> {
    read_entry(PROFILE).map(Option::unwrap_or_default)
}
pub(super) fn apply(profile: &Network) -> Result<()> {
    if profile.kind == 0 || !profile.remember {
        forget(PROFILE)
    } else {
        save(PROFILE, profile)
    }
}
fn forget(target: &str) -> Result<()> {
    let key = wide(target);
    // SAFETY: key is nul-terminated and lives through this synchronous call.
    if unsafe { CredDeleteW(key.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_NOT_FOUND as i32) {
            return Err(error.into());
        }
    }
    Ok(())
}
fn save(target: &str, profile: &Network) -> Result<()> {
    profile.value()?;
    let mut key = wide(target);
    let mut payload = serde_json::to_vec(&(
        profile.kind,
        &profile.server,
        &profile.port,
        &profile.user,
        &profile.password,
    ))?;
    ensure!(
        payload.len() <= CRED_MAX_CREDENTIAL_BLOB_SIZE as usize,
        "Слишком длинные параметры прокси"
    );
    // SAFETY: all optional fields of CREDENTIALW accept zero or null.
    let mut credential: CREDENTIALW = unsafe { std::mem::zeroed() };
    credential.Type = CRED_TYPE_GENERIC;
    credential.Persist = CRED_PERSIST_LOCAL_MACHINE;
    credential.TargetName = key.as_mut_ptr();
    credential.CredentialBlob = payload.as_mut_ptr();
    credential.CredentialBlobSize = payload.len() as u32;
    // SAFETY: both owned buffers remain valid for the duration of CredWriteW.
    if unsafe { CredWriteW(&credential, 0) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(())
}
fn read_entry(target: &str) -> Result<Option<Network>> {
    let key = wide(target);
    let mut entry = std::ptr::null_mut();
    // SAFETY: entry is a valid out parameter and key is nul-terminated.
    if unsafe { CredReadW(key.as_ptr(), CRED_TYPE_GENERIC, 0, &mut entry) } == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_NOT_FOUND as i32) {
            return Ok(None);
        }
        return Err(error.into());
    }
    // SAFETY: successful CredReadW owns a single allocation. Copy before freeing it.
    let payload = unsafe {
        let record = &*entry;
        let bytes = if record.CredentialBlob.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(record.CredentialBlob, record.CredentialBlobSize as usize)
                .to_vec()
        };
        CredFree(entry.cast());
        bytes
    };
    let (kind, server, port, user, password) =
        serde_json::from_slice::<(usize, String, String, String, String)>(&payload)?;
    ensure!((1..=3).contains(&kind), "Неизвестный тип прокси");
    let profile = Network {
        kind,
        server,
        port,
        user,
        password,
        remember: true,
    };
    profile.value()?;
    Ok(Some(profile))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "writes and removes an isolated test entry in Windows Credential Manager"]
    fn round_trip() -> Result<()> {
        let key = format!("Sonora/Test/{}", std::process::id());
        ensure!(read_entry(&key)?.is_none(), "Занято тестовое имя");
        let sample = Network {
            kind: 1,
            server: "127.0.0.1".into(),
            port: "1080".into(),
            user: "тест".into(),
            password: "example@:/".into(),
            remember: true,
        };
        save(&key, &sample)?;
        let result = read_entry(&key);
        forget(&key)?;
        let stored = result?.unwrap();
        assert!(stored.value()? == sample.value()? && stored.remember);
        assert!(read_entry(&key)?.is_none());
        Ok(())
    }
}

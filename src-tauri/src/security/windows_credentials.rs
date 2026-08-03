use crate::security::credential_store::{CredentialError, CredentialStore, SecretBytes};
use std::ptr::null_mut;
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW,
    CredWriteW,
};
use windows::core::{HRESULT, PWSTR};
use zeroize::Zeroizing;

const PRODUCTION_TARGET: &str = "ExhibitionNote/DeepSeekApiKey";

pub struct WindowsCredentialStore {
    target: String,
}

impl WindowsCredentialStore {
    pub fn production() -> Self {
        Self::for_target(PRODUCTION_TARGET)
    }

    pub fn for_target(target: impl Into<String>) -> Self {
        Self {
            target: target.into(),
        }
    }

    fn wide_target(&self) -> Vec<u16> {
        self.target.encode_utf16().chain(Some(0)).collect()
    }
}

impl CredentialStore for WindowsCredentialStore {
    fn set_deepseek_api_key(&self, value: &str) -> Result<(), CredentialError> {
        let trimmed = value.trim();
        if trimmed.is_empty() || trimmed.len() > 512 || trimmed.chars().any(char::is_control) {
            return Err(CredentialError::InvalidKey);
        }
        let mut target = self.wide_target();
        let mut blob = Zeroizing::new(trimmed.as_bytes().to_vec());
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_mut_ptr()),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: all pointers reference live buffers for the duration of the synchronous call.
        unsafe { CredWriteW(&credential, 0) }.map_err(|_| CredentialError::Platform)
    }

    fn get_deepseek_api_key(&self) -> Result<Option<SecretBytes>, CredentialError> {
        let mut target = self.wide_target();
        let mut raw: *mut CREDENTIALW = null_mut();
        // SAFETY: the API initializes `raw` on success and owns it until CredFree.
        if let Err(error) = unsafe {
            CredReadW(
                PWSTR(target.as_mut_ptr()),
                CRED_TYPE_GENERIC,
                None,
                &mut raw,
            )
        } {
            if error.code() == HRESULT::from_win32(ERROR_NOT_FOUND.0) {
                return Ok(None);
            }
            return Err(CredentialError::Platform);
        }
        if raw.is_null() {
            return Err(CredentialError::Platform);
        }
        // SAFETY: CredReadW returned a valid CREDENTIALW and blob for the reported size.
        let bytes = unsafe {
            let credential = &*raw;
            let result = if credential.CredentialBlobSize == 0 {
                Vec::new()
            } else if credential.CredentialBlob.is_null() {
                CredFree(raw.cast());
                return Err(CredentialError::Platform);
            } else {
                std::slice::from_raw_parts(
                    credential.CredentialBlob,
                    credential.CredentialBlobSize as usize,
                )
                .to_vec()
            };
            CredFree(raw.cast());
            result
        };
        let secret = SecretBytes::new(bytes);
        if secret.as_bytes().is_empty()
            || secret.as_bytes().len() > 512
            || std::str::from_utf8(secret.as_bytes()).is_err()
        {
            return Err(CredentialError::Platform);
        }
        Ok(Some(secret))
    }

    fn clear_deepseek_api_key(&self) -> Result<(), CredentialError> {
        let mut target = self.wide_target();
        // SAFETY: target is a valid null-terminated UTF-16 string for the synchronous call.
        match unsafe { CredDeleteW(PWSTR(target.as_mut_ptr()), CRED_TYPE_GENERIC, None) } {
            Ok(()) => Ok(()),
            Err(error) if error.code() == HRESULT::from_win32(ERROR_NOT_FOUND.0) => Ok(()),
            Err(_) => Err(CredentialError::Platform),
        }
    }
}

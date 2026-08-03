use crate::error::CommandErrorDto;
use crate::security::CredentialManager;
use crate::security::credential_store::{CredentialError, CredentialStore};
use serde::Serialize;
use tauri::State;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialStatusDto {
    pub configured: bool,
}

pub fn set_key_with_store(
    store: &dyn CredentialStore,
    api_key: &str,
) -> Result<CredentialStatusDto, CommandErrorDto> {
    store.set_deepseek_api_key(api_key).map_err(map_error)?;
    Ok(CredentialStatusDto { configured: true })
}

pub fn status_with_store(
    store: &dyn CredentialStore,
) -> Result<CredentialStatusDto, CommandErrorDto> {
    Ok(CredentialStatusDto {
        configured: store.get_deepseek_api_key().map_err(map_error)?.is_some(),
    })
}

pub fn clear_key_with_store(
    store: &dyn CredentialStore,
) -> Result<CredentialStatusDto, CommandErrorDto> {
    store.clear_deepseek_api_key().map_err(map_error)?;
    Ok(CredentialStatusDto { configured: false })
}

#[tauri::command]
pub async fn set_deepseek_api_key(
    credentials: State<'_, CredentialManager>,
    api_key: String,
) -> Result<CredentialStatusDto, CommandErrorDto> {
    set_key_with_store(credentials.store(), &api_key)
}

#[tauri::command]
pub async fn get_deepseek_credential_status(
    credentials: State<'_, CredentialManager>,
) -> Result<CredentialStatusDto, CommandErrorDto> {
    status_with_store(credentials.store())
}

#[tauri::command]
pub async fn clear_deepseek_api_key(
    credentials: State<'_, CredentialManager>,
) -> Result<CredentialStatusDto, CommandErrorDto> {
    clear_key_with_store(credentials.store())
}

fn map_error(error: CredentialError) -> CommandErrorDto {
    match error {
        CredentialError::InvalidKey => CommandErrorDto::validation(
            std::collections::BTreeMap::from([("apiKey".into(), "invalid_api_key".into())]),
        ),
        CredentialError::Platform => CommandErrorDto::persistence("credential_store_failed"),
    }
}

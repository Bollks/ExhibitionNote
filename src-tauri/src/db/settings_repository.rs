use crate::db::Database;
use crate::domain::settings::MAX_SETTING_VALUE_JSON_BYTES;
pub use crate::domain::settings::{
    AppSettingsDto, BackupPolicyDto, OcrBenchmarkSummaryDto, UpdateAppSettingsRequestDto,
};
use crate::write_gate::DataWriteGate;
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const SETTING_KEYS: [&str; 5] = [
    "default_time_zone",
    "deepseek_model",
    "backup_policy",
    "deepseek_notice_acknowledged",
    "ocr_benchmark_result",
];

#[derive(Debug)]
pub enum SettingsRepositoryError {
    Validation(BTreeMap<String, String>),
    InvalidStoredSettings,
    Persistence,
}

impl SettingsRepositoryError {
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Validation(_) => "validation_failed",
            Self::InvalidStoredSettings => "invalid_stored_settings",
            Self::Persistence => "settings_persistence_failed",
        }
    }

    pub fn field_errors(&self) -> Option<BTreeMap<String, String>> {
        match self {
            Self::Validation(errors) => Some(errors.clone()),
            _ => None,
        }
    }
}

pub async fn get_app_settings(
    database: &Database,
) -> Result<AppSettingsDto, SettingsRepositoryError> {
    database
        .connection
        .call(read_settings)
        .await
        .map_err(|_| SettingsRepositoryError::InvalidStoredSettings)
}

pub async fn update_app_settings(
    database: &Database,
    write_gate: &Arc<DataWriteGate>,
    request: UpdateAppSettingsRequestDto,
) -> Result<AppSettingsDto, SettingsRepositoryError> {
    let mut settings = AppSettingsDto::from(request);
    settings
        .validate_and_normalize()
        .map_err(SettingsRepositoryError::Validation)?;
    let values = serialize_values(&settings).map_err(|_| SettingsRepositoryError::Persistence)?;
    let permit = write_gate.acquire().await;
    write_gate
        .verify(&permit)
        .map_err(|_| SettingsRepositoryError::Persistence)?;
    database.connection.call(move |connection| {
        ensure_allowlisted_rows(connection)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let updated_at_ms = now_ms().map_err(|_| rusqlite::Error::InvalidQuery)?;
        for (key, value_json) in values {
            transaction.execute(
                "INSERT INTO app_settings(key, value_json, updated_at_ms) VALUES (?1, ?2, ?3) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at_ms = excluded.updated_at_ms",
                params![key, value_json, updated_at_ms],
            )?;
        }
        transaction.commit()
    }).await.map_err(|_| SettingsRepositoryError::Persistence)?;
    Ok(settings)
}

fn read_settings(connection: &mut rusqlite::Connection) -> rusqlite::Result<AppSettingsDto> {
    ensure_allowlisted_rows(connection)?;
    let mut settings = AppSettingsDto::default();
    let mut statement = connection.prepare("SELECT key, value_json FROM app_settings")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (key, value_json) = row?;
        if value_json.len() > MAX_SETTING_VALUE_JSON_BYTES {
            return Err(rusqlite::Error::InvalidQuery);
        }
        match key.as_str() {
            "default_time_zone" => {
                settings.default_time_zone =
                    serde_json::from_str(&value_json).map_err(|_| rusqlite::Error::InvalidQuery)?
            }
            "deepseek_model" => {
                settings.deepseek_model =
                    serde_json::from_str(&value_json).map_err(|_| rusqlite::Error::InvalidQuery)?
            }
            "backup_policy" => {
                settings.backup_policy =
                    serde_json::from_str(&value_json).map_err(|_| rusqlite::Error::InvalidQuery)?
            }
            "deepseek_notice_acknowledged" => {
                settings.deepseek_notice_acknowledged =
                    serde_json::from_str(&value_json).map_err(|_| rusqlite::Error::InvalidQuery)?
            }
            "ocr_benchmark_result" => {
                settings.ocr_benchmark_result =
                    serde_json::from_str(&value_json).map_err(|_| rusqlite::Error::InvalidQuery)?
            }
            _ => return Err(rusqlite::Error::InvalidQuery),
        }
    }
    settings
        .validate_and_normalize()
        .map_err(|_| rusqlite::Error::InvalidQuery)?;
    Ok(settings)
}

fn ensure_allowlisted_rows(connection: &rusqlite::Connection) -> rusqlite::Result<()> {
    let unknown: Option<String> = connection.query_row(
        "SELECT key FROM app_settings WHERE key NOT IN ('default_time_zone', 'deepseek_model', 'backup_policy', 'deepseek_notice_acknowledged', 'ocr_benchmark_result') LIMIT 1",
        [],
        |row| row.get(0),
    ).optional()?;
    if unknown.is_some() {
        Err(rusqlite::Error::InvalidQuery)
    } else {
        Ok(())
    }
}

fn serialize_values(
    settings: &AppSettingsDto,
) -> Result<Vec<(&'static str, String)>, serde_json::Error> {
    let values = vec![
        (
            SETTING_KEYS[0],
            serde_json::to_string(&settings.default_time_zone)?,
        ),
        (
            SETTING_KEYS[1],
            serde_json::to_string(&settings.deepseek_model)?,
        ),
        (
            SETTING_KEYS[2],
            serde_json::to_string(&settings.backup_policy)?,
        ),
        (
            SETTING_KEYS[3],
            serde_json::to_string(&settings.deepseek_notice_acknowledged)?,
        ),
        (
            SETTING_KEYS[4],
            serde_json::to_string(&settings.ocr_benchmark_result)?,
        ),
    ];
    if values
        .iter()
        .all(|(_, value)| value.len() <= MAX_SETTING_VALUE_JSON_BYTES)
    {
        Ok(values)
    } else {
        Err(serde_json::Error::io(std::io::Error::other(
            "setting too large",
        )))
    }
}

fn now_ms() -> Result<i64, std::time::SystemTimeError> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as i64)
}

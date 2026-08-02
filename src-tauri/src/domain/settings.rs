use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const AUTOMATIC_INTERVAL_HOURS: u8 = 24;
pub const MAX_SETTING_VALUE_JSON_BYTES: usize = 65_536;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppSettingsDto {
    pub default_time_zone: String,
    pub deepseek_model: String,
    pub backup_policy: BackupPolicyDto,
    pub deepseek_notice_acknowledged: bool,
    pub ocr_benchmark_result: Option<OcrBenchmarkSummaryDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateAppSettingsRequestDto {
    pub default_time_zone: String,
    pub deepseek_model: String,
    pub backup_policy: BackupPolicyDto,
    pub deepseek_notice_acknowledged: bool,
    pub ocr_benchmark_result: Option<OcrBenchmarkSummaryDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupPolicyDto {
    pub automatic_interval_hours: u8,
    pub daily_retention: u8,
    pub weekly_retention: u8,
    pub safety_retention: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OcrBenchmarkSummaryDto {
    pub passed: bool,
    pub measured_at_ms: i64,
    pub report_sha256: String,
}

impl Default for AppSettingsDto {
    fn default() -> Self {
        Self {
            default_time_zone: "Asia/Shanghai".into(),
            deepseek_model: "deepseek-v4-flash".into(),
            backup_policy: BackupPolicyDto {
                automatic_interval_hours: AUTOMATIC_INTERVAL_HOURS,
                daily_retention: 7,
                weekly_retention: 4,
                safety_retention: 3,
            },
            deepseek_notice_acknowledged: false,
            ocr_benchmark_result: None,
        }
    }
}

impl From<UpdateAppSettingsRequestDto> for AppSettingsDto {
    fn from(request: UpdateAppSettingsRequestDto) -> Self {
        Self {
            default_time_zone: request.default_time_zone,
            deepseek_model: request.deepseek_model,
            backup_policy: request.backup_policy,
            deepseek_notice_acknowledged: request.deepseek_notice_acknowledged,
            ocr_benchmark_result: request.ocr_benchmark_result,
        }
    }
}

impl AppSettingsDto {
    pub fn validate_and_normalize(&mut self) -> Result<(), BTreeMap<String, String>> {
        let mut errors = BTreeMap::new();
        if self.default_time_zone.parse::<Tz>().is_err() {
            errors.insert("defaultTimeZone".into(), "invalid_time_zone".into());
        }

        self.deepseek_model = self.deepseek_model.trim().to_owned();
        if !(1..=200).contains(&self.deepseek_model.chars().count()) {
            errors.insert("deepseekModel".into(), "invalid_model_length".into());
        }

        if self.backup_policy.automatic_interval_hours != AUTOMATIC_INTERVAL_HOURS {
            errors.insert(
                "backupPolicy.automaticIntervalHours".into(),
                "unsupported_automatic_interval".into(),
            );
        }
        for (field, value) in [
            ("dailyRetention", self.backup_policy.daily_retention),
            ("weeklyRetention", self.backup_policy.weekly_retention),
            ("safetyRetention", self.backup_policy.safety_retention),
        ] {
            if !(1..=100).contains(&value) {
                errors.insert(format!("backupPolicy.{field}"), "invalid_retention".into());
            }
        }
        if let Some(summary) = &self.ocr_benchmark_result
            && (summary.measured_at_ms < 0
                || summary.report_sha256.len() != 64
                || !summary
                    .report_sha256
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit()))
        {
            errors.insert(
                "ocrBenchmarkResult".into(),
                "invalid_benchmark_summary".into(),
            );
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

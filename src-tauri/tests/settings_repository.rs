use exhibition_note_lib::app_paths::AppPaths;
use exhibition_note_lib::db::settings_repository::{
    AppSettingsDto, BackupPolicyDto, OcrBenchmarkSummaryDto, UpdateAppSettingsRequestDto,
    get_app_settings, update_app_settings,
};
use exhibition_note_lib::durable_fs::PlatformDurableFs;
use exhibition_note_lib::generation::startup::reconcile_startup;
use std::path::PathBuf;
use tempfile::tempdir;

fn paths(root: PathBuf) -> AppPaths {
    let store = root.join("store");
    AppPaths {
        generations: store.join("generations"),
        active_marker: store.join("active-generation.json"),
        restore_journal: store.join("restore-journal.json"),
        staging: root.join("staging"),
        quarantine: root.join("quarantine"),
        backups: root.join("backups"),
        logs: root.join("logs"),
        store,
        root,
    }
}

fn defaults() -> AppSettingsDto {
    AppSettingsDto {
        default_time_zone: "Asia/Shanghai".into(),
        deepseek_model: "deepseek-v4-flash".into(),
        backup_policy: BackupPolicyDto {
            automatic_interval_hours: 24,
            daily_retention: 7,
            weekly_retention: 4,
            safety_retention: 3,
        },
        deepseek_notice_acknowledged: false,
        ocr_benchmark_result: None,
    }
}

async fn runtime() -> (
    tempfile::TempDir,
    AppPaths,
    exhibition_note_lib::state::RuntimeServices,
) {
    let directory = tempdir().unwrap();
    let paths = paths(directory.path().join("data"));
    let runtime = reconcile_startup(&paths, &PlatformDurableFs).await.unwrap();
    (directory, paths, runtime)
}

#[tokio::test]
async fn first_read_returns_the_exact_typed_defaults() {
    let (_directory, _paths, runtime) = runtime().await;
    assert_eq!(
        get_app_settings(&runtime.database).await.unwrap(),
        defaults()
    );
    runtime.database.close().await.unwrap();
}

#[tokio::test]
async fn rejects_invalid_values_and_unknown_database_keys_without_changing_prior_settings() {
    let (_directory, paths, runtime) = runtime().await;
    let mut invalid = request_from(&defaults());
    invalid.default_time_zone = "Mars/Olympus_Mons".into();
    assert_eq!(
        update_app_settings(&runtime.database, &runtime.write_gate, invalid)
            .await
            .unwrap_err()
            .code(),
        "validation_failed"
    );
    assert_eq!(
        get_app_settings(&runtime.database).await.unwrap(),
        defaults()
    );

    runtime.database.close().await.unwrap();
    let connection =
        rusqlite::Connection::open(paths.generation(read_active_generation(&paths)).database)
            .unwrap();
    connection.execute("INSERT INTO app_settings(key, value_json, updated_at_ms) VALUES ('unapproved_key', 'null', 1)", []).unwrap();
    drop(connection);
    let runtime = reconcile_startup(&paths, &PlatformDurableFs).await.unwrap();
    assert_eq!(
        get_app_settings(&runtime.database)
            .await
            .unwrap_err()
            .code(),
        "invalid_stored_settings"
    );
    runtime.database.close().await.unwrap();
}

#[tokio::test]
async fn validates_trimmed_model_retention_and_json_size_and_rolls_back_a_failed_update() {
    let (_directory, _paths, runtime) = runtime().await;
    let saved = UpdateAppSettingsRequestDto {
        default_time_zone: "Europe/Paris".into(),
        deepseek_model: "  deepseek-v4-flash  ".into(),
        backup_policy: BackupPolicyDto {
            automatic_interval_hours: 24,
            daily_retention: 20,
            weekly_retention: 10,
            safety_retention: 5,
        },
        deepseek_notice_acknowledged: true,
        ocr_benchmark_result: Some(OcrBenchmarkSummaryDto {
            passed: true,
            measured_at_ms: 1,
            report_sha256: "a".repeat(64),
        }),
    };
    let expected = update_app_settings(&runtime.database, &runtime.write_gate, saved)
        .await
        .unwrap();
    assert_eq!(expected.deepseek_model, "deepseek-v4-flash");

    for invalid in [
        UpdateAppSettingsRequestDto {
            default_time_zone: "UTC".into(),
            deepseek_model: " ".into(),
            ..request_from(&expected)
        },
        UpdateAppSettingsRequestDto {
            default_time_zone: "UTC".into(),
            deepseek_model: "x".repeat(201),
            ..request_from(&expected)
        },
        UpdateAppSettingsRequestDto {
            backup_policy: BackupPolicyDto {
                daily_retention: 0,
                ..expected.backup_policy.clone()
            },
            ..request_from(&expected)
        },
        UpdateAppSettingsRequestDto {
            backup_policy: BackupPolicyDto {
                automatic_interval_hours: 25,
                ..expected.backup_policy.clone()
            },
            ..request_from(&expected)
        },
    ] {
        assert_eq!(
            update_app_settings(&runtime.database, &runtime.write_gate, invalid)
                .await
                .unwrap_err()
                .code(),
            "validation_failed"
        );
    }
    assert_eq!(get_app_settings(&runtime.database).await.unwrap(), expected);

    runtime.database.close().await.unwrap();
}

#[tokio::test]
async fn rejects_unknown_request_keys_and_setting_json_larger_than_64_kib() {
    let (_directory, paths, runtime) = runtime().await;
    assert!(serde_json::from_str::<UpdateAppSettingsRequestDto>(
        r#"{"defaultTimeZone":"Asia/Shanghai","deepseekModel":"deepseek-v4-flash","backupPolicy":{"automaticIntervalHours":24,"dailyRetention":7,"weeklyRetention":4,"safetyRetention":3},"deepseekNoticeAcknowledged":false,"ocrBenchmarkResult":null,"unapprovedKey":true}"#,
    )
    .is_err());

    runtime.database.close().await.unwrap();
    let connection =
        rusqlite::Connection::open(paths.generation(read_active_generation(&paths)).database)
            .unwrap();
    assert!(
        connection
            .execute(
                "INSERT INTO app_settings(key, value_json, updated_at_ms) VALUES (?1, ?2, 1)",
                rusqlite::params!["deepseek_model", format!("\"{}\"", "x".repeat(65_537))],
            )
            .is_err()
    );
}

#[tokio::test]
async fn an_abort_during_a_later_upsert_rolls_back_every_setting_to_the_baseline() {
    let (_directory, paths, runtime) = runtime().await;
    let baseline = update_app_settings(
        &runtime.database,
        &runtime.write_gate,
        UpdateAppSettingsRequestDto {
            default_time_zone: "Europe/Paris".into(),
            deepseek_model: "baseline-model".into(),
            backup_policy: BackupPolicyDto {
                automatic_interval_hours: 24,
                daily_retention: 20,
                weekly_retention: 10,
                safety_retention: 5,
            },
            deepseek_notice_acknowledged: true,
            ocr_benchmark_result: Some(OcrBenchmarkSummaryDto {
                passed: true,
                measured_at_ms: 100,
                report_sha256: "b".repeat(64),
            }),
        },
    )
    .await
    .unwrap();
    runtime.database.close().await.unwrap();

    let database_path = paths.generation(read_active_generation(&paths)).database;
    let connection = rusqlite::Connection::open(&database_path).unwrap();
    connection
        .execute_batch(
            "CREATE TRIGGER abort_backup_policy_update \
             BEFORE UPDATE OF value_json ON app_settings \
             WHEN NEW.key = 'backup_policy' \
             BEGIN SELECT RAISE(ABORT, 'forced_settings_failure'); END;",
        )
        .unwrap();
    drop(connection);

    let runtime = reconcile_startup(&paths, &PlatformDurableFs).await.unwrap();
    let error = update_app_settings(
        &runtime.database,
        &runtime.write_gate,
        UpdateAppSettingsRequestDto {
            default_time_zone: "America/New_York".into(),
            deepseek_model: "attempted-model".into(),
            backup_policy: BackupPolicyDto {
                automatic_interval_hours: 24,
                daily_retention: 30,
                weekly_retention: 15,
                safety_retention: 7,
            },
            deepseek_notice_acknowledged: false,
            ocr_benchmark_result: None,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(error.code(), "settings_persistence_failed");
    runtime.database.close().await.unwrap();

    let connection = rusqlite::Connection::open(&database_path).unwrap();
    connection
        .execute_batch("DROP TRIGGER abort_backup_policy_update;")
        .unwrap();
    drop(connection);

    let restarted = reconcile_startup(&paths, &PlatformDurableFs).await.unwrap();
    assert_eq!(
        get_app_settings(&restarted.database).await.unwrap(),
        baseline
    );
    restarted.database.close().await.unwrap();
}

#[tokio::test]
async fn saved_settings_survive_close_and_reopen_of_the_active_generation() {
    let (_directory, paths, runtime) = runtime().await;
    let request = UpdateAppSettingsRequestDto {
        default_time_zone: "America/New_York".into(),
        deepseek_model: "local-model".into(),
        backup_policy: BackupPolicyDto {
            automatic_interval_hours: 24,
            daily_retention: 11,
            weekly_retention: 8,
            safety_retention: 4,
        },
        deepseek_notice_acknowledged: true,
        ocr_benchmark_result: None,
    };
    let saved = update_app_settings(&runtime.database, &runtime.write_gate, request)
        .await
        .unwrap();
    runtime.database.close().await.unwrap();

    let restarted = reconcile_startup(&paths, &PlatformDurableFs).await.unwrap();
    assert_eq!(get_app_settings(&restarted.database).await.unwrap(), saved);
    restarted.database.close().await.unwrap();
}

fn request_from(settings: &AppSettingsDto) -> UpdateAppSettingsRequestDto {
    UpdateAppSettingsRequestDto {
        default_time_zone: settings.default_time_zone.clone(),
        deepseek_model: settings.deepseek_model.clone(),
        backup_policy: settings.backup_policy.clone(),
        deepseek_notice_acknowledged: settings.deepseek_notice_acknowledged,
        ocr_benchmark_result: settings.ocr_benchmark_result.clone(),
    }
}

fn read_active_generation(paths: &AppPaths) -> uuid::Uuid {
    exhibition_note_lib::generation::marker::read_active_marker(paths)
        .unwrap()
        .generation_id
}

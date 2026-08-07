#![allow(dead_code, unused_imports)]
#[path = "../src/app_paths.rs"]
mod app_paths;
#[path = "../src/artifact/mod.rs"]
mod artifact;
#[path = "../src/clock.rs"]
mod clock;
#[path = "../src/db/mod.rs"]
mod db;
#[path = "../src/domain/mod.rs"]
mod domain;
#[path = "../src/durable_fs.rs"]
mod durable_fs;
#[path = "../src/generation/mod.rs"]
mod generation;
#[path = "../src/services/mod.rs"]
mod services;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/transfer/mod.rs"]
mod transfer;
#[path = "../src/write_gate.rs"]
mod write_gate;

use app_paths::AppPaths;
use db::exhibition_repository::{
    ArchiveFilter, ExhibitionListQuery, NewExhibitionRecord, create_exhibition, list_exhibitions,
};
use domain::exhibition::{ConfirmedExhibitionInputDto, CreatedVia, DateKind, LifecycleStatus};
use durable_fs::PlatformDurableFs;
use generation::startup::reconcile_startup;
use tempfile::tempdir;
use transfer::{ConflictAction, ImportKind};
use uuid::Uuid;

fn record(name: &str) -> NewExhibitionRecord {
    NewExhibitionRecord {
        id: Uuid::now_v7(),
        exhibition: ConfirmedExhibitionInputDto {
            name: name.into(),
            date_kind: DateKind::SingleDay,
            start_date: Some("2026-08-09".into()),
            end_date_inclusive: Some("2026-08-09".into()),
            time_zone: "Asia/Shanghai".into(),
            venue_name: Some("中大管院善思堂M203".into()),
            address: None,
            opening_hours_text: Some("14:00".into()),
            ticket_price_text: None,
            original_text: "原始介绍".into(),
            source_url: None,
            notes: None,
        },
        created_via: CreatedVia::Manual,
        lifecycle_status: LifecycleStatus::Active,
        archived_at_ms: None,
        extraction_model: None,
        extraction_schema_version: None,
        confirmed_at_ms: 1,
        revision: 1,
        created_at_ms: 1,
        updated_at_ms: 1,
    }
}

async fn runtime(root: &std::path::Path) -> state::RuntimeServices {
    reconcile_startup(
        &AppPaths::from_test_root(root.to_owned()),
        &PlatformDurableFs,
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn json_export_previews_then_imports_only_after_confirmed_pre_backup() {
    let directory = tempdir().unwrap();
    let source = runtime(&directory.path().join("source")).await;
    create_exhibition(&source.database, record("JSON 往返展览"))
        .await
        .unwrap();
    let export_path = directory.path().join("export.json");
    let exported = transfer::export_json(&source, &export_path).await.unwrap();
    assert_eq!(exported.record_count, 1);
    let text = std::fs::read_to_string(&export_path).unwrap();
    assert!(!text.contains("api_key"));
    assert!(!text.contains("ocr_benchmark_result"));

    let target = runtime(&directory.path().join("target")).await;
    let preview = transfer::preview_import(
        &target,
        &target.import_sessions,
        ImportKind::Json,
        &export_path,
    )
    .await
    .unwrap();
    assert_eq!((preview.new_count, preview.conflict_count), (1, 0));
    let committed = transfer::commit_import(
        &target,
        &target.import_sessions,
        preview.session_id,
        ConflictAction::Skip,
    )
    .await
    .unwrap();
    assert_eq!(committed.imported_count, 1);
    let page = list_exhibitions(
        &target.database,
        ExhibitionListQuery {
            search: None,
            archive_filter: ArchiveFilter::All,
            lifecycle_status: None,
            date_kind: None,
            limit: 10,
            cursor: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(page.items[0].name, "JSON 往返展览");
    assert!(
        services::backup::list_backups(&target)
            .unwrap()
            .iter()
            .any(|item| item.kind == artifact::manifest::BackupKind::PreImport)
    );
}

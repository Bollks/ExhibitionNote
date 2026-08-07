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
            date_kind: DateKind::Unknown,
            start_date: None,
            end_date_inclusive: None,
            time_zone: "Asia/Shanghai".into(),
            venue_name: Some("场馆,甲\n二层".into()),
            address: None,
            opening_hours_text: None,
            ticket_price_text: Some("免费".into()),
            original_text: "含\"引号\"的原文".into(),
            source_url: None,
            notes: Some(String::new()),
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
async fn csv_round_trip_preserves_chinese_quotes_lines_null_empty_and_formula_text() {
    let directory = tempdir().unwrap();
    let source = runtime(&directory.path().join("source")).await;
    create_exhibition(&source.database, record(" \t=SUM(A1:A2)"))
        .await
        .unwrap();
    let path = directory.path().join("export.csv");
    transfer::export_csv(&source, &path).await.unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(&[0xef, 0xbb, 0xbf]));
    assert!(
        String::from_utf8_lossy(&bytes).contains("'=SUM")
            || String::from_utf8_lossy(&bytes).contains("' ")
    );
    let target = runtime(&directory.path().join("target")).await;
    let preview =
        transfer::preview_import(&target, &target.import_sessions, ImportKind::Csv, &path)
            .await
            .unwrap();
    transfer::commit_import(
        &target,
        &target.import_sessions,
        preview.session_id,
        ConflictAction::Skip,
    )
    .await
    .unwrap();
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
    assert_eq!(page.items[0].name, " \t=SUM(A1:A2)");
    assert_eq!(page.items[0].venue_name.as_deref(), Some("场馆,甲\n二层"));
    assert_eq!(page.items[0].address, None);
    assert_eq!(page.items[0].notes.as_deref(), Some(""));
}

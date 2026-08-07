#![allow(dead_code, unused_imports)]

#[path = "../src/artifact/mod.rs"]
mod artifact;

#[path = "../src/app_paths.rs"]
mod app_paths;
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
use clock::{Clock, IdGenerator};
use db::exhibition_repository::{ArchiveFilter, ExhibitionListQuery};
use domain::exhibition::{
    ConfirmedExhibitionInputDto, CreateConfirmedExhibitionRequestDto, CreationProvenanceDto,
    DateKind, LifecycleStatus,
};
use durable_fs::PlatformDurableFs;
use generation::startup::reconcile_startup;
use services::deepseek::receipt_registry::DeepSeekReceiptRegistry;
use services::exhibitions::{
    DeleteExhibitionRequestDto, SetExhibitionArchivedRequestDto, SetExhibitionLifecycleRequestDto,
    UpdateExhibitionRequestDto, create_confirmed_exhibition, delete_exhibition, list_exhibitions,
    set_exhibition_archived, set_exhibition_lifecycle, update_exhibition,
};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::Instant;
use tempfile::tempdir;
use uuid::Uuid;

struct FakeClock(i64);
impl Clock for FakeClock {
    fn now_ms(&self) -> Result<i64, &'static str> {
        Ok(self.0)
    }
}

struct FakeIds(Uuid);
impl IdGenerator for FakeIds {
    fn next_id(&self) -> Uuid {
        self.0
    }
}

fn input(name: &str) -> ConfirmedExhibitionInputDto {
    ConfirmedExhibitionInputDto {
        name: name.into(),
        date_kind: DateKind::SingleDay,
        start_date: Some("2026-08-02".into()),
        end_date_inclusive: Some("2026-08-02".into()),
        time_zone: "Asia/Shanghai".into(),
        venue_name: None,
        address: None,
        opening_hours_text: None,
        ticket_price_text: None,
        original_text: String::new(),
        source_url: None,
        notes: None,
    }
}

fn request(name: &str) -> CreateConfirmedExhibitionRequestDto {
    CreateConfirmedExhibitionRequestDto {
        exhibition: input(name),
        provenance: CreationProvenanceDto::Manual,
        source_image_draft_ids: Vec::new(),
    }
}

async fn runtime() -> (tempfile::TempDir, state::RuntimeServices) {
    let directory = tempdir().unwrap();
    let paths = AppPaths::from_test_root(directory.path().join("data"));
    let runtime = reconcile_startup(&paths, &PlatformDurableFs).await.unwrap();
    (directory, runtime)
}

#[tokio::test]
async fn manual_create_owns_all_identity_status_and_audit_fields() {
    let (_directory, runtime) = runtime().await;
    let id = Uuid::parse_str("018f89f0-8904-7cc5-b824-2f540120f25f").unwrap();
    let created = create_confirmed_exhibition(
        &runtime.database,
        &runtime.write_gate,
        request("  用户确认的展览  "),
        None,
        &FakeClock(123_456),
        &FakeIds(id),
    )
    .await
    .unwrap();

    assert_eq!(created.id, id);
    assert_eq!(created.name, "用户确认的展览");
    assert_eq!(created.lifecycle_status, LifecycleStatus::Active);
    assert_eq!(created.archived_at_ms, None);
    assert_eq!(created.revision, 1);
    assert_eq!(
        (
            created.confirmed_at_ms,
            created.created_at_ms,
            created.updated_at_ms
        ),
        (123_456, 123_456, 123_456)
    );
    assert_eq!(created.extraction_model, None);
    assert_eq!(created.extraction_schema_version, None);
    runtime.database.close().await.unwrap();
}

#[tokio::test]
async fn rejects_unissued_deepseek_provenance_and_ocr_drafts_without_writes() {
    let (_directory, runtime) = runtime().await;
    let id = Uuid::parse_str("018f89f0-8904-7cc5-b824-2f540120f25f").unwrap();
    let mut deepseek = request("模型记录");
    deepseek.provenance = CreationProvenanceDto::DeepSeek { receipt_id: id };
    assert_eq!(
        create_confirmed_exhibition(
            &runtime.database,
            &runtime.write_gate,
            deepseek,
            None,
            &FakeClock(1),
            &FakeIds(id)
        )
        .await
        .unwrap_err()
        .code(),
        "feature_not_ready"
    );

    let mut ocr = request("图片记录");
    ocr.source_image_draft_ids.push(id);
    assert_eq!(
        create_confirmed_exhibition(
            &runtime.database,
            &runtime.write_gate,
            ocr,
            None,
            &FakeClock(1),
            &FakeIds(id)
        )
        .await
        .unwrap_err()
        .code(),
        "ocr_not_enabled"
    );
    assert!(
        list_exhibitions(
            &runtime.database,
            ExhibitionListQuery {
                search: None,
                archive_filter: ArchiveFilter::All,
                lifecycle_status: None,
                date_kind: None,
                limit: 10,
                cursor: None
            }
        )
        .await
        .unwrap()
        .items
        .is_empty()
    );
    runtime.database.close().await.unwrap();
}

#[tokio::test]
async fn accepts_one_trusted_deepseek_receipt_and_consumes_it_after_commit() {
    let (_directory, runtime) = runtime().await;
    let record_id = Uuid::parse_str("018f89f0-8904-7cc5-b824-2f540120f25f").unwrap();
    let registry = Arc::new(DeepSeekReceiptRegistry::default());
    let source_hash: [u8; 32] = Sha256::digest(b"").into();
    let receipt_id = registry
        .issue(
            Uuid::now_v7(),
            "deepseek-v4-flash".into(),
            1,
            source_hash,
            Instant::now(),
        )
        .unwrap();
    let mut deepseek = request("用户复核后的模型记录");
    deepseek.provenance = CreationProvenanceDto::DeepSeek { receipt_id };
    let created = create_confirmed_exhibition(
        &runtime.database,
        &runtime.write_gate,
        deepseek.clone(),
        Some(&registry),
        &FakeClock(1),
        &FakeIds(record_id),
    )
    .await
    .unwrap();
    assert_eq!(
        created.created_via,
        domain::exhibition::CreatedVia::DeepseekConfirmed
    );
    assert_eq!(
        created.extraction_model.as_deref(),
        Some("deepseek-v4-flash")
    );
    assert_eq!(created.extraction_schema_version, Some(1));
    assert_eq!(
        create_confirmed_exhibition(
            &runtime.database,
            &runtime.write_gate,
            deepseek,
            Some(&registry),
            &FakeClock(2),
            &FakeIds(Uuid::now_v7()),
        )
        .await
        .unwrap_err()
        .code(),
        "invalid_extraction_receipt"
    );
    runtime.database.close().await.unwrap();
}

#[tokio::test]
async fn mutations_increment_revision_and_reject_stale_writers() {
    let (_directory, runtime) = runtime().await;
    let id = Uuid::parse_str("018f89f0-8904-7cc5-b824-2f540120f25f").unwrap();
    let created = create_confirmed_exhibition(
        &runtime.database,
        &runtime.write_gate,
        request("初始"),
        None,
        &FakeClock(10),
        &FakeIds(id),
    )
    .await
    .unwrap();
    let updated = update_exhibition(
        &runtime.database,
        &runtime.write_gate,
        UpdateExhibitionRequestDto {
            id,
            expected_revision: created.revision,
            exhibition: input("已编辑"),
        },
        &FakeClock(20),
    )
    .await
    .unwrap();
    assert_eq!(
        (
            updated.name.as_str(),
            updated.revision,
            updated.updated_at_ms
        ),
        ("已编辑", 2, 20)
    );
    assert_eq!(
        update_exhibition(
            &runtime.database,
            &runtime.write_gate,
            UpdateExhibitionRequestDto {
                id,
                expected_revision: 1,
                exhibition: input("过期编辑")
            },
            &FakeClock(30)
        )
        .await
        .unwrap_err()
        .code(),
        "revision_conflict"
    );

    let cancelled = set_exhibition_lifecycle(
        &runtime.database,
        &runtime.write_gate,
        SetExhibitionLifecycleRequestDto {
            id,
            expected_revision: 2,
            lifecycle_status: LifecycleStatus::Cancelled,
        },
        &FakeClock(30),
    )
    .await
    .unwrap();
    let archived = set_exhibition_archived(
        &runtime.database,
        &runtime.write_gate,
        SetExhibitionArchivedRequestDto {
            id,
            expected_revision: cancelled.revision,
            archived: true,
        },
        &FakeClock(40),
    )
    .await
    .unwrap();
    assert_eq!(archived.lifecycle_status, LifecycleStatus::Cancelled);
    assert_eq!(archived.archived_at_ms, Some(40));

    let deleted = delete_exhibition(
        &runtime.database,
        &runtime.write_gate,
        &runtime.generation.attachments,
        DeleteExhibitionRequestDto {
            id,
            expected_revision: archived.revision,
        },
    )
    .await
    .unwrap();
    assert_eq!(deleted.cleanup_warning_count, 0);
    runtime.database.close().await.unwrap();
}

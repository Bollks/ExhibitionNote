#![allow(dead_code, unused_imports)]
#[path = "../src/artifact/mod.rs"]
mod artifact;
#[path = "../src/clock.rs"]
mod clock;
#[path = "../src/services/mod.rs"]
mod services;
#[path = "../src/transfer/mod.rs"]
mod transfer;

#[path = "../src/app_paths.rs"]
mod app_paths;
#[path = "../src/db/mod.rs"]
mod db;
#[path = "../src/domain/mod.rs"]
mod domain;
#[path = "../src/durable_fs.rs"]
mod durable_fs;
#[path = "../src/generation/mod.rs"]
mod generation;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/write_gate.rs"]
mod write_gate;

use app_paths::AppPaths;
use db::exhibition_repository::{
    ArchiveFilter, ExhibitionCursor, ExhibitionListQuery, NewExhibitionRecord, create_exhibition,
    get_exhibition, list_calendar_exhibitions, list_exhibitions, set_exhibition_archived,
    set_exhibition_lifecycle,
};
use domain::exhibition::{ConfirmedExhibitionInputDto, CreatedVia, DateKind, LifecycleStatus};
use durable_fs::PlatformDurableFs;
use generation::startup::reconcile_startup;
use tempfile::tempdir;
use uuid::Uuid;

fn input(
    name: &str,
    date_kind: DateKind,
    start: Option<&str>,
    end: Option<&str>,
) -> ConfirmedExhibitionInputDto {
    ConfirmedExhibitionInputDto {
        name: name.into(),
        date_kind,
        start_date: start.map(str::to_owned),
        end_date_inclusive: end.map(str::to_owned),
        time_zone: "Asia/Shanghai".into(),
        venue_name: Some("城市艺术中心".into()),
        address: Some("示例路 1 号".into()),
        opening_hours_text: None,
        ticket_price_text: None,
        original_text: String::new(),
        source_url: None,
        notes: None,
    }
}

fn record(id: &str, name: &str, updated_at_ms: i64) -> NewExhibitionRecord {
    NewExhibitionRecord {
        id: Uuid::parse_str(id).unwrap(),
        exhibition: input(
            name,
            DateKind::Range,
            Some("2026-08-01"),
            Some("2026-08-03"),
        ),
        created_via: CreatedVia::Manual,
        lifecycle_status: LifecycleStatus::Active,
        archived_at_ms: None,
        extraction_model: None,
        extraction_schema_version: None,
        confirmed_at_ms: updated_at_ms,
        revision: 1,
        created_at_ms: updated_at_ms,
        updated_at_ms,
    }
}

async fn runtime() -> (tempfile::TempDir, state::RuntimeServices) {
    let directory = tempdir().unwrap();
    let paths = AppPaths::from_test_root(directory.path().join("data"));
    let runtime = reconcile_startup(&paths, &PlatformDurableFs).await.unwrap();
    (directory, runtime)
}

fn query(search: Option<&str>, limit: u32) -> ExhibitionListQuery {
    ExhibitionListQuery {
        search: search.map(str::to_owned),
        archive_filter: ArchiveFilter::Unarchived,
        lifecycle_status: None,
        date_kind: None,
        limit,
        cursor: None,
    }
}

#[tokio::test]
async fn creates_and_reopens_a_complete_record() {
    let (_directory, runtime) = runtime().await;
    let expected = record("018f89f0-8904-7cc5-b824-2f540120f25f", "跨月展", 100);
    let created = create_exhibition(&runtime.database, expected.clone())
        .await
        .unwrap();
    assert_eq!(created.name, "跨月展");
    assert_eq!(created.revision, 1);

    let path = runtime.database.path().to_owned();
    runtime.database.close().await.unwrap();
    let reopened = db::open_database(path).await.unwrap();
    assert_eq!(
        get_exhibition(&reopened, expected.id).await.unwrap(),
        created
    );
    reopened.close().await.unwrap();
}

#[tokio::test]
async fn native_generation_restart_preserves_the_stage_three_acceptance_set() {
    let directory = tempdir().unwrap();
    let paths = AppPaths::from_test_root(directory.path().join("data"));
    let runtime = reconcile_startup(&paths, &PlatformDurableFs).await.unwrap();
    let cases = [
        (
            "018f89f0-8904-7cc5-b824-2f540120f201",
            "日期待定",
            DateKind::Unknown,
            None,
            None,
        ),
        (
            "018f89f0-8904-7cc5-b824-2f540120f202",
            "单日展",
            DateKind::SingleDay,
            Some("2026-08-02"),
            Some("2026-08-02"),
        ),
        (
            "018f89f0-8904-7cc5-b824-2f540120f203",
            "跨月展",
            DateKind::Range,
            Some("2026-07-30"),
            Some("2026-08-03"),
        ),
        (
            "018f89f0-8904-7cc5-b824-2f540120f204",
            "跨年展",
            DateKind::Range,
            Some("2026-12-30"),
            Some("2027-01-03"),
        ),
        (
            "018f89f0-8904-7cc5-b824-2f540120f205",
            "同期展甲",
            DateKind::Range,
            Some("2026-08-02"),
            Some("2026-08-06"),
        ),
        (
            "018f89f0-8904-7cc5-b824-2f540120f206",
            "同期展乙",
            DateKind::Range,
            Some("2026-08-02"),
            Some("2026-08-06"),
        ),
        (
            "018f89f0-8904-7cc5-b824-2f540120f207",
            "已取消展",
            DateKind::Range,
            Some("2026-08-01"),
            Some("2026-08-10"),
        ),
        (
            "018f89f0-8904-7cc5-b824-2f540120f208",
            "已归档展",
            DateKind::Range,
            Some("2026-08-01"),
            Some("2026-08-10"),
        ),
    ];
    for (index, (id, name, kind, start, end)) in cases.iter().enumerate() {
        let mut value = record(id, name, 100 + index as i64);
        value.exhibition = input(name, *kind, *start, *end);
        create_exhibition(&runtime.database, value).await.unwrap();
    }
    let cancelled_id = Uuid::parse_str(cases[6].0).unwrap();
    let archived_id = Uuid::parse_str(cases[7].0).unwrap();
    set_exhibition_lifecycle(
        &runtime.database,
        cancelled_id,
        1,
        LifecycleStatus::Cancelled,
        200,
    )
    .await
    .unwrap();
    set_exhibition_archived(&runtime.database, archived_id, 1, Some(201), 201)
        .await
        .unwrap();

    runtime.database.close().await.unwrap();
    let restarted = reconcile_startup(&paths, &PlatformDurableFs).await.unwrap();
    let all = list_exhibitions(
        &restarted.database,
        ExhibitionListQuery {
            archive_filter: ArchiveFilter::All,
            ..query(None, 20)
        },
    )
    .await
    .unwrap();
    assert_eq!(all.items.len(), 8);
    assert_eq!(
        get_exhibition(&restarted.database, cancelled_id)
            .await
            .unwrap()
            .lifecycle_status,
        LifecycleStatus::Cancelled
    );
    let archived = get_exhibition(&restarted.database, archived_id)
        .await
        .unwrap();
    assert_eq!(archived.archived_at_ms, Some(201));
    assert_eq!(archived.revision, 2);

    let august = list_calendar_exhibitions(&restarted.database, "2026-08-01", "2026-09-01", false)
        .await
        .unwrap();
    assert_eq!(august.len(), 5);
    assert!(august.iter().any(|item| item.name == "跨月展"));
    assert_eq!(
        august
            .iter()
            .filter(|item| item.start_date.as_deref() == Some("2026-08-02"))
            .count(),
        3
    );
    let january = list_calendar_exhibitions(&restarted.database, "2027-01-01", "2027-02-01", false)
        .await
        .unwrap();
    assert_eq!(january.len(), 1);
    assert_eq!(january[0].name, "跨年展");
    restarted.database.close().await.unwrap();
}

#[tokio::test]
async fn searches_name_venue_address_and_treats_wildcards_literally() {
    let (_directory, runtime) = runtime().await;
    let mut values = [
        record("018f89f0-8904-7cc5-b824-2f540120f251", "名称命中", 10),
        record(
            "018f89f0-8904-7cc5-b824-2f540120f252",
            "含有 100%_\\ 标记",
            20,
        ),
        record("018f89f0-8904-7cc5-b824-2f540120f253", "其他", 30),
    ];
    values[0].exhibition.venue_name = Some("场馆命中".into());
    values[2].exhibition.address = Some("地址命中".into());
    for value in values {
        create_exhibition(&runtime.database, value).await.unwrap();
    }

    for term in ["名称命中", "场馆命中", "地址命中", "100%_\\"] {
        let page = list_exhibitions(&runtime.database, query(Some(term), 10))
            .await
            .unwrap();
        assert_eq!(page.items.len(), 1, "search term: {term}");
    }
    assert!(
        list_exhibitions(&runtime.database, query(Some("%"), 10))
            .await
            .unwrap()
            .items
            .iter()
            .all(|item| item.name.contains('%'))
    );
    runtime.database.close().await.unwrap();
}

#[tokio::test]
async fn filters_and_keyset_paginates_in_stable_descending_order() {
    let (_directory, runtime) = runtime().await;
    for value in [
        record("018f89f0-8904-7cc5-b824-2f540120f251", "一", 10),
        record("018f89f0-8904-7cc5-b824-2f540120f252", "二", 20),
        record("018f89f0-8904-7cc5-b824-2f540120f253", "三", 20),
    ] {
        create_exhibition(&runtime.database, value).await.unwrap();
    }

    let first = list_exhibitions(&runtime.database, query(None, 2))
        .await
        .unwrap();
    assert_eq!(
        first
            .items
            .iter()
            .map(|item| item.name.as_str())
            .collect::<Vec<_>>(),
        ["三", "二"]
    );
    let second = list_exhibitions(
        &runtime.database,
        ExhibitionListQuery {
            cursor: first.next_cursor,
            ..query(None, 2)
        },
    )
    .await
    .unwrap();
    assert_eq!(
        second
            .items
            .iter()
            .map(|item| item.name.as_str())
            .collect::<Vec<_>>(),
        ["一"]
    );

    for limit in [0, 101] {
        assert_eq!(
            list_exhibitions(&runtime.database, query(None, limit))
                .await
                .unwrap_err()
                .code(),
            "invalid_list_limit"
        );
    }
    runtime.database.close().await.unwrap();
}

#[tokio::test]
async fn applies_archive_lifecycle_and_date_kind_filters_independently() {
    let (_directory, runtime) = runtime().await;
    let active = record("018f89f0-8904-7cc5-b824-2f540120f251", "正常", 10);
    let cancelled = record("018f89f0-8904-7cc5-b824-2f540120f252", "取消", 20);
    let mut unknown = record("018f89f0-8904-7cc5-b824-2f540120f253", "待定", 30);
    unknown.exhibition = input("待定", DateKind::Unknown, None, None);
    for value in [active.clone(), cancelled.clone(), unknown.clone()] {
        create_exhibition(&runtime.database, value).await.unwrap();
    }
    set_exhibition_lifecycle(
        &runtime.database,
        cancelled.id,
        1,
        LifecycleStatus::Cancelled,
        40,
    )
    .await
    .unwrap();
    set_exhibition_archived(&runtime.database, unknown.id, 1, Some(50), 50)
        .await
        .unwrap();

    let cancelled_page = list_exhibitions(
        &runtime.database,
        ExhibitionListQuery {
            lifecycle_status: Some(LifecycleStatus::Cancelled),
            ..query(None, 10)
        },
    )
    .await
    .unwrap();
    assert_eq!(
        cancelled_page
            .items
            .iter()
            .map(|item| item.name.as_str())
            .collect::<Vec<_>>(),
        ["取消"]
    );
    let archived_unknown = list_exhibitions(
        &runtime.database,
        ExhibitionListQuery {
            archive_filter: ArchiveFilter::Archived,
            date_kind: Some(DateKind::Unknown),
            ..query(None, 10)
        },
    )
    .await
    .unwrap();
    assert_eq!(
        archived_unknown
            .items
            .iter()
            .map(|item| item.name.as_str())
            .collect::<Vec<_>>(),
        ["待定"]
    );
    runtime.database.close().await.unwrap();
}

#[tokio::test]
async fn calendar_query_uses_exact_overlap_boundaries() {
    let (_directory, runtime) = runtime().await;
    let cases = [
        (
            "018f89f0-8904-7cc5-b824-2f540120f251",
            "前一日",
            "2026-07-31",
            "2026-07-31",
        ),
        (
            "018f89f0-8904-7cc5-b824-2f540120f252",
            "起始日",
            "2026-08-01",
            "2026-08-01",
        ),
        (
            "018f89f0-8904-7cc5-b824-2f540120f253",
            "跨月",
            "2026-07-30",
            "2026-08-02",
        ),
        (
            "018f89f0-8904-7cc5-b824-2f540120f254",
            "结束边界外",
            "2026-09-01",
            "2026-09-02",
        ),
        (
            "018f89f0-8904-7cc5-b824-2f540120f255",
            "跨年",
            "2026-12-31",
            "2027-01-02",
        ),
    ];
    for (id, name, start, end) in cases {
        let mut value = record(id, name, 10);
        value.exhibition = input(name, DateKind::Range, Some(start), Some(end));
        create_exhibition(&runtime.database, value).await.unwrap();
    }

    let august = list_calendar_exhibitions(&runtime.database, "2026-08-01", "2026-09-01", false)
        .await
        .unwrap();
    assert_eq!(
        august
            .iter()
            .map(|item| item.name.as_str())
            .collect::<Vec<_>>(),
        ["跨月", "起始日"]
    );
    let new_year = list_calendar_exhibitions(&runtime.database, "2027-01-01", "2027-02-01", false)
        .await
        .unwrap();
    assert_eq!(
        new_year
            .iter()
            .map(|item| item.name.as_str())
            .collect::<Vec<_>>(),
        ["跨年"]
    );
    runtime.database.close().await.unwrap();
}

#![cfg(feature = "ocr")]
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
use domain::exhibition::{
    ConfirmedExhibitionInputDto, CreateConfirmedExhibitionRequestDto, CreationProvenanceDto,
    DateKind,
};
use durable_fs::PlatformDurableFs;
use generation::startup::reconcile_startup;
use image::{DynamicImage, ImageFormat, RgbaImage};
use services::exhibitions::create_confirmed_exhibition_with_images;
use std::io::Cursor;
use tempfile::tempdir;
use uuid::Uuid;

struct FakeClock;
impl Clock for FakeClock {
    fn now_ms(&self) -> Result<i64, &'static str> {
        Ok(123_456)
    }
}
struct FakeIds(Uuid);
impl IdGenerator for FakeIds {
    fn next_id(&self) -> Uuid {
        self.0
    }
}

fn png() -> Vec<u8> {
    let mut bytes = Vec::new();
    DynamicImage::ImageRgba8(RgbaImage::from_pixel(4, 3, image::Rgba([9, 8, 7, 255])))
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

#[tokio::test]
async fn confirmed_image_is_webp_and_metadata_commits_with_exhibition() {
    let directory = tempdir().unwrap();
    let paths = AppPaths::from_test_root(directory.path().join("data"));
    let runtime = reconcile_startup(&paths, &PlatformDurableFs).await.unwrap();
    let draft = runtime.image_drafts.stage("image/png", &png()).unwrap();
    let exhibition_id = Uuid::now_v7();
    let request = CreateConfirmedExhibitionRequestDto {
        exhibition: ConfirmedExhibitionInputDto {
            name: "图片展览".into(),
            date_kind: DateKind::Unknown,
            start_date: None,
            end_date_inclusive: None,
            time_zone: "Asia/Shanghai".into(),
            venue_name: None,
            address: None,
            opening_hours_text: None,
            ticket_price_text: None,
            original_text: "来自图片".into(),
            source_url: None,
            notes: None,
        },
        provenance: CreationProvenanceDto::Manual,
        source_image_draft_ids: vec![draft.draft_id],
    };
    let created = create_confirmed_exhibition_with_images(
        &runtime.database,
        &runtime.write_gate,
        &runtime.image_drafts,
        &runtime.generation.attachments,
        request,
        None,
        &FakeClock,
        &FakeIds(exhibition_id),
    )
    .await
    .unwrap();
    assert_eq!(created.id, exhibition_id);
    let attachments =
        db::exhibition_repository::list_exhibition_attachments(&runtime.database, exhibition_id)
            .await
            .unwrap();
    assert_eq!(attachments.len(), 1);
    assert_eq!(attachments[0].mime_type, "image/webp");
    let stored = db::exhibition_repository::get_attachment(&runtime.database, attachments[0].id)
        .await
        .unwrap();
    let bytes = std::fs::read(runtime.generation.attachments.join(stored.relative_path)).unwrap();
    assert!(bytes.starts_with(b"RIFF"));
    assert_eq!(
        runtime.image_drafts.discard(draft.draft_id),
        Err(services::image_drafts::DraftError::MissingOrUnavailable)
    );
}

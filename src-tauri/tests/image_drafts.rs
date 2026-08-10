#![cfg(feature = "ocr")]

use exhibition_note_lib::services::image_drafts::{DraftError, ImageDraftRegistry};
use image::{DynamicImage, ImageFormat, RgbaImage};
use std::io::Cursor;
use tempfile::tempdir;
use uuid::Uuid;

fn png() -> Vec<u8> {
    let mut bytes = Vec::new();
    DynamicImage::ImageRgba8(RgbaImage::from_pixel(2, 3, image::Rgba([1, 2, 3, 255])))
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

#[test]
fn stages_reserves_releases_and_discards_one_exact_file() {
    let root = tempdir().unwrap();
    let staging = root.path().join("staging");
    let registry =
        ImageDraftRegistry::open(staging.clone(), &root.path().join("quarantine")).unwrap();
    let draft = registry.stage("image/png", &png()).unwrap();
    assert_eq!((draft.width, draft.height), (2, 3));
    let operation = Uuid::now_v7();
    let lease = registry.reserve_many(&[draft.draft_id], operation).unwrap();
    assert_eq!(lease.drafts().len(), 1);
    assert_eq!(
        registry.discard(draft.draft_id),
        Err(DraftError::MissingOrUnavailable)
    );
    drop(lease);
    registry.discard(draft.draft_id).unwrap();
    assert!(std::fs::read_dir(staging).unwrap().next().is_none());
}

#[test]
fn rejects_mime_mismatch_duplicate_reservation_and_quarantines_crash_left_file() {
    let root = tempdir().unwrap();
    let staging = root.path().join("staging");
    let quarantine = root.path().join("quarantine");
    let registry = ImageDraftRegistry::open(staging.clone(), &quarantine).unwrap();
    assert_eq!(
        registry.stage("image/jpeg", &png()),
        Err(DraftError::InvalidMime)
    );
    let draft = registry.stage("image/png", &png()).unwrap();
    assert_eq!(
        registry
            .reserve_many(&[draft.draft_id, draft.draft_id], Uuid::now_v7())
            .err(),
        Some(DraftError::MissingOrUnavailable)
    );
    drop(registry);
    let reopened = ImageDraftRegistry::open(staging.clone(), &quarantine).unwrap();
    drop(reopened);
    assert!(std::fs::read_dir(staging).unwrap().next().is_none());
    assert!(std::fs::read_dir(quarantine).unwrap().next().is_some());
}

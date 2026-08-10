use crate::domain::attachment::NewAttachmentRecord;
use crate::durable_fs::{DurableFs, PlatformDurableFs};
use crate::services::image_drafts::{DraftError, ReservedImageDraft, validate_image};
use image::{GenericImageView, imageops::FilterType};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const MAX_ATTACHMENT_SIDE: u32 = 2_560;
const MAX_FINAL_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentStoreError {
    InvalidDraft,
    LimitExceeded,
    Persistence,
}

pub struct PublishedAttachments {
    pub records: Vec<NewAttachmentRecord>,
    paths: Vec<PathBuf>,
}

impl PublishedAttachments {
    pub fn compensate(self) -> u32 {
        self.paths
            .into_iter()
            .filter(|path| fs::remove_file(path).is_err())
            .count() as u32
    }
}

pub fn publish_drafts(
    drafts: &[ReservedImageDraft],
    exhibition_id: Uuid,
    attachments_root: &Path,
    created_at_ms: i64,
) -> Result<PublishedAttachments, AttachmentStoreError> {
    fs::create_dir_all(attachments_root).map_err(|_| AttachmentStoreError::Persistence)?;
    let mut records = Vec::with_capacity(drafts.len());
    let mut paths = Vec::with_capacity(drafts.len());
    for draft in drafts {
        match publish_one(draft, exhibition_id, attachments_root, created_at_ms) {
            Ok((record, path)) => {
                records.push(record);
                paths.push(path);
            }
            Err(error) => {
                for path in paths {
                    let _ = fs::remove_file(path);
                }
                return Err(error);
            }
        }
    }
    Ok(PublishedAttachments { records, paths })
}

fn publish_one(
    draft: &ReservedImageDraft,
    exhibition_id: Uuid,
    attachments_root: &Path,
    created_at_ms: i64,
) -> Result<(NewAttachmentRecord, PathBuf), AttachmentStoreError> {
    let source = fs::read(&draft.path).map_err(|_| AttachmentStoreError::Persistence)?;
    validate_image(&draft.mime_type, &source).map_err(map_draft_error)?;
    let decoded =
        image::load_from_memory(&source).map_err(|_| AttachmentStoreError::InvalidDraft)?;
    let (width, height) = decoded.dimensions();
    let resized = if width > MAX_ATTACHMENT_SIDE || height > MAX_ATTACHMENT_SIDE {
        decoded.resize(
            MAX_ATTACHMENT_SIDE,
            MAX_ATTACHMENT_SIDE,
            FilterType::Lanczos3,
        )
    } else {
        decoded
    };
    let rgba = resized.to_rgba8();
    let (final_width, final_height) = rgba.dimensions();
    let encoded = webp::Encoder::from_rgba(rgba.as_raw(), final_width, final_height).encode(85.0);
    let bytes: &[u8] = encoded.as_ref();
    if bytes.len() > MAX_FINAL_BYTES {
        return Err(AttachmentStoreError::LimitExceeded);
    }
    let attachment_id = Uuid::now_v7();
    let relative_path = format!("{attachment_id}.webp");
    let final_path = attachments_root.join(&relative_path);
    let temp_path = attachments_root.join(format!(".{attachment_id}.tmp"));
    let mut temp = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp_path)
        .map_err(|_| AttachmentStoreError::Persistence)?;
    temp.write_all(bytes)
        .map_err(|_| AttachmentStoreError::Persistence)?;
    PlatformDurableFs
        .flush_file(&temp)
        .map_err(|_| AttachmentStoreError::Persistence)?;
    drop(temp);
    let verified = fs::read(&temp_path).map_err(|_| AttachmentStoreError::Persistence)?;
    let sha256 = format!("{:x}", Sha256::digest(&verified));
    if verified.len() != bytes.len()
        || Sha256::digest(&verified).as_slice() != Sha256::digest(bytes).as_slice()
        || image::load_from_memory_with_format(&verified, image::ImageFormat::WebP).is_err()
    {
        let _ = fs::remove_file(&temp_path);
        return Err(AttachmentStoreError::Persistence);
    }
    PlatformDurableFs
        .publish_new(&temp_path, &final_path)
        .map_err(|_| AttachmentStoreError::Persistence)?;
    Ok((
        NewAttachmentRecord {
            id: attachment_id,
            exhibition_id,
            relative_path,
            width: final_width,
            height: final_height,
            file_size: verified.len() as u64,
            sha256,
            created_at_ms,
        },
        final_path,
    ))
}

fn map_draft_error(error: DraftError) -> AttachmentStoreError {
    match error {
        DraftError::LimitExceeded => AttachmentStoreError::LimitExceeded,
        DraftError::Persistence => AttachmentStoreError::Persistence,
        _ => AttachmentStoreError::InvalidDraft,
    }
}

pub fn quarantine_orphan_files(
    attachments_root: &Path,
    quarantine_root: &Path,
    referenced: &HashSet<String>,
) -> Result<(), AttachmentStoreError> {
    let mut orphans = Vec::new();
    for entry in fs::read_dir(attachments_root).map_err(|_| AttachmentStoreError::Persistence)? {
        let entry = entry.map_err(|_| AttachmentStoreError::Persistence)?;
        let metadata =
            fs::symlink_metadata(entry.path()).map_err(|_| AttachmentStoreError::Persistence)?;
        let name = entry.file_name().to_string_lossy().to_string();
        if !metadata.is_file() || is_reparse_point(&metadata) {
            continue;
        }
        let formal = Path::new(&name)
            .extension()
            .and_then(|value| value.to_str())
            == Some("webp")
            && Path::new(&name)
                .file_stem()
                .and_then(|value| value.to_str())
                .and_then(|value| Uuid::parse_str(value).ok())
                .is_some();
        let temporary = name.starts_with('.') && name.ends_with(".tmp");
        if temporary || (formal && !referenced.contains(&name)) {
            orphans.push(entry.path());
        }
    }
    if orphans.is_empty() {
        return Ok(());
    }
    let target = quarantine_root.join(format!("attachment-{}", Uuid::now_v7()));
    fs::create_dir_all(&target).map_err(|_| AttachmentStoreError::Persistence)?;
    for path in orphans {
        let destination = target.join(path.file_name().ok_or(AttachmentStoreError::Persistence)?);
        fs::rename(path, destination).map_err(|_| AttachmentStoreError::Persistence)?;
    }
    Ok(())
}

#[cfg(windows)]
fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes() & 0x400 != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_metadata: &fs::Metadata) -> bool {
    false
}

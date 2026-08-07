use image::GenericImageView;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub const MAX_SOURCE_BYTES: usize = 25 * 1024 * 1024;
pub const MAX_SOURCE_SIDE: u32 = 12_000;
pub const MAX_SOURCE_PIXELS: u64 = 40_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageDraftDto {
    pub draft_id: Uuid,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub byte_count: u64,
}

#[derive(Debug, Clone)]
pub struct ReservedImageDraft {
    pub draft_id: Uuid,
    pub path: PathBuf,
    pub mime_type: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DraftState {
    Available,
    Reserved(Uuid),
}

#[derive(Debug, Clone)]
struct DraftEntry {
    dto: ImageDraftDto,
    path: PathBuf,
    state: DraftState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftError {
    InvalidMime,
    InvalidBody,
    InvalidImage,
    LimitExceeded,
    MissingOrUnavailable,
    Persistence,
}

struct RegistryInner {
    entries: Mutex<HashMap<Uuid, DraftEntry>>,
}

#[derive(Clone)]
pub struct ImageDraftRegistry {
    staging: PathBuf,
    inner: Arc<RegistryInner>,
}

pub struct ImageDraftReservation {
    inner: Arc<RegistryInner>,
    operation_id: Uuid,
    drafts: Vec<ReservedImageDraft>,
    consumed: bool,
}

impl ImageDraftRegistry {
    pub fn open(staging: PathBuf, quarantine_root: &Path) -> Result<Self, DraftError> {
        fs::create_dir_all(&staging).map_err(|_| DraftError::Persistence)?;
        quarantine_crash_left_drafts(&staging, quarantine_root)?;
        Ok(Self {
            staging,
            inner: Arc::new(RegistryInner {
                entries: Mutex::new(HashMap::new()),
            }),
        })
    }

    pub fn stage(&self, declared_mime: &str, bytes: &[u8]) -> Result<ImageDraftDto, DraftError> {
        let mime = validate_image(declared_mime, bytes)?;
        let decoded = image::load_from_memory(bytes).map_err(|_| DraftError::InvalidImage)?;
        let (width, height) = decoded.dimensions();
        validate_dimensions(width, height)?;
        let draft_id = Uuid::now_v7();
        let path = self.staging.join(format!("draft-image-{draft_id}.bin"));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|_| DraftError::Persistence)?;
        file.write_all(bytes).map_err(|_| DraftError::Persistence)?;
        file.sync_all().map_err(|_| DraftError::Persistence)?;
        drop(file);
        let verified = fs::read(&path).map_err(|_| DraftError::Persistence)?;
        if verified.len() != bytes.len()
            || Sha256::digest(&verified).as_slice() != Sha256::digest(bytes).as_slice()
        {
            let _ = fs::remove_file(&path);
            return Err(DraftError::Persistence);
        }
        let dto = ImageDraftDto {
            draft_id,
            mime_type: mime.to_owned(),
            width,
            height,
            byte_count: bytes.len() as u64,
        };
        self.inner
            .entries
            .lock()
            .map_err(|_| DraftError::Persistence)?
            .insert(
                draft_id,
                DraftEntry {
                    dto: dto.clone(),
                    path,
                    state: DraftState::Available,
                },
            );
        Ok(dto)
    }

    pub fn discard(&self, draft_id: Uuid) -> Result<(), DraftError> {
        let entry = {
            let mut entries = self
                .inner
                .entries
                .lock()
                .map_err(|_| DraftError::Persistence)?;
            let entry = entries
                .get(&draft_id)
                .ok_or(DraftError::MissingOrUnavailable)?;
            if entry.state != DraftState::Available {
                return Err(DraftError::MissingOrUnavailable);
            }
            entries.remove(&draft_id).expect("checked draft exists")
        };
        match fs::remove_file(entry.path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(DraftError::Persistence),
        }
    }

    pub fn reserve_many(
        &self,
        draft_ids: &[Uuid],
        operation_id: Uuid,
    ) -> Result<ImageDraftReservation, DraftError> {
        let unique = draft_ids.iter().copied().collect::<HashSet<_>>();
        if unique.len() != draft_ids.len() {
            return Err(DraftError::MissingOrUnavailable);
        }
        let mut entries = self
            .inner
            .entries
            .lock()
            .map_err(|_| DraftError::Persistence)?;
        if draft_ids.iter().any(|id| {
            entries
                .get(id)
                .is_none_or(|entry| entry.state != DraftState::Available)
        }) {
            return Err(DraftError::MissingOrUnavailable);
        }
        let drafts = draft_ids
            .iter()
            .map(|id| {
                let entry = entries.get_mut(id).expect("validated draft exists");
                entry.state = DraftState::Reserved(operation_id);
                ReservedImageDraft {
                    draft_id: *id,
                    path: entry.path.clone(),
                    mime_type: entry.dto.mime_type.clone(),
                }
            })
            .collect();
        drop(entries);
        Ok(ImageDraftReservation {
            inner: Arc::clone(&self.inner),
            operation_id,
            drafts,
            consumed: false,
        })
    }
}

impl ImageDraftReservation {
    pub fn drafts(&self) -> &[ReservedImageDraft] {
        &self.drafts
    }

    pub fn consume_after_database_commit(mut self) {
        if let Ok(mut entries) = self.inner.entries.lock() {
            for draft in &self.drafts {
                if entries
                    .get(&draft.draft_id)
                    .is_some_and(|entry| entry.state == DraftState::Reserved(self.operation_id))
                {
                    entries.remove(&draft.draft_id);
                    let _ = fs::remove_file(&draft.path);
                }
            }
        }
        self.consumed = true;
    }
}

impl Drop for ImageDraftReservation {
    fn drop(&mut self) {
        if self.consumed {
            return;
        }
        if let Ok(mut entries) = self.inner.entries.lock() {
            for draft in &self.drafts {
                if let Some(entry) = entries.get_mut(&draft.draft_id) {
                    if entry.state == DraftState::Reserved(self.operation_id) {
                        entry.state = DraftState::Available;
                    }
                }
            }
        }
    }
}

pub fn validate_image<'a>(declared_mime: &'a str, bytes: &[u8]) -> Result<&'a str, DraftError> {
    if bytes.is_empty() || bytes.len() > MAX_SOURCE_BYTES {
        return Err(DraftError::LimitExceeded);
    }
    let detected = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        return Err(DraftError::InvalidImage);
    };
    if declared_mime != detected {
        return Err(DraftError::InvalidMime);
    }
    Ok(detected)
}

fn validate_dimensions(width: u32, height: u32) -> Result<(), DraftError> {
    if width == 0
        || height == 0
        || width > MAX_SOURCE_SIDE
        || height > MAX_SOURCE_SIDE
        || u64::from(width) * u64::from(height) > MAX_SOURCE_PIXELS
    {
        Err(DraftError::LimitExceeded)
    } else {
        Ok(())
    }
}

fn quarantine_crash_left_drafts(staging: &Path, quarantine_root: &Path) -> Result<(), DraftError> {
    let mut candidates = Vec::new();
    for entry in fs::read_dir(staging).map_err(|_| DraftError::Persistence)? {
        let entry = entry.map_err(|_| DraftError::Persistence)?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let metadata = fs::symlink_metadata(entry.path()).map_err(|_| DraftError::Persistence)?;
        if metadata.is_file()
            && !is_reparse_point(&metadata)
            && name.starts_with("draft-image-")
            && name.ends_with(".bin")
        {
            candidates.push(entry.path());
        }
    }
    if candidates.is_empty() {
        return Ok(());
    }
    let target = quarantine_root.join(format!("draft-{}", Uuid::now_v7()));
    fs::create_dir_all(&target).map_err(|_| DraftError::Persistence)?;
    for path in candidates {
        let destination = target.join(path.file_name().ok_or(DraftError::Persistence)?);
        fs::rename(path, destination).map_err(|_| DraftError::Persistence)?;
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

use crate::artifact::manifest::{ArtifactKind, ArtifactManifestV1};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Component, Path};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const MAX_ENTRIES: usize = 10_000;
const MAX_ENTRY_BYTES: u64 = 512 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactError {
    Invalid,
    LimitExceeded,
    Io,
}

pub fn build_store_archive(
    manifest: &ArtifactManifestV1,
    payloads: &[(String, std::path::PathBuf)],
    destination: &Path,
) -> Result<(), ArtifactError> {
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .map_err(|_| ArtifactError::Io)?;
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    writer
        .start_file("manifest.json", options)
        .map_err(|_| ArtifactError::Io)?;
    writer
        .write_all(&serde_json::to_vec(manifest).map_err(|_| ArtifactError::Invalid)?)
        .map_err(|_| ArtifactError::Io)?;
    for (name, path) in payloads {
        validate_payload_path(name)?;
        writer
            .start_file(name, options)
            .map_err(|_| ArtifactError::Io)?;
        let mut source = File::open(path).map_err(|_| ArtifactError::Io)?;
        std::io::copy(&mut source, &mut writer).map_err(|_| ArtifactError::Io)?;
    }
    let file = writer.finish().map_err(|_| ArtifactError::Io)?;
    file.sync_all().map_err(|_| ArtifactError::Io)
}

pub fn validate_archive(
    path: &Path,
    expected: ArtifactKind,
) -> Result<ArtifactManifestV1, ArtifactError> {
    let file = File::open(path).map_err(|_| ArtifactError::Io)?;
    let mut archive = ZipArchive::new(file).map_err(|_| ArtifactError::Invalid)?;
    if archive.is_empty() || archive.len() > MAX_ENTRIES + 1 {
        return Err(ArtifactError::LimitExceeded);
    }
    let mut names = HashSet::new();
    let mut payloads = HashMap::new();
    let mut manifest_bytes = None;
    let mut total = 0_u64;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|_| ArtifactError::Invalid)?;
        let name = entry.name().to_owned();
        if !names.insert(name.clone())
            || entry.is_dir()
            || entry.compression() != CompressionMethod::Stored
        {
            return Err(ArtifactError::Invalid);
        }
        if entry.size() > MAX_ENTRY_BYTES {
            return Err(ArtifactError::LimitExceeded);
        }
        total = total
            .checked_add(entry.size())
            .ok_or(ArtifactError::LimitExceeded)?;
        if total > MAX_TOTAL_BYTES {
            return Err(ArtifactError::LimitExceeded);
        }
        let mut bytes = Vec::with_capacity(entry.size().min(1024 * 1024) as usize);
        entry
            .read_to_end(&mut bytes)
            .map_err(|_| ArtifactError::Io)?;
        if bytes.len() as u64 != entry.size() {
            return Err(ArtifactError::Invalid);
        }
        if name == "manifest.json" {
            if bytes.len() > 1024 * 1024 || manifest_bytes.replace(bytes).is_some() {
                return Err(ArtifactError::Invalid);
            }
        } else {
            validate_payload_path(&name)?;
            payloads.insert(name, bytes);
        }
    }
    let manifest: ArtifactManifestV1 =
        serde_json::from_slice(&manifest_bytes.ok_or(ArtifactError::Invalid)?)
            .map_err(|_| ArtifactError::Invalid)?;
    if manifest.format_version != 1
        || manifest.artifact_kind != expected
        || (expected == ArtifactKind::Backup) != manifest.backup_kind.is_some()
        || manifest.entries.len() != payloads.len()
    {
        return Err(ArtifactError::Invalid);
    }
    let mut declared = HashSet::new();
    for item in &manifest.entries {
        validate_payload_path(&item.relative_path)?;
        if !declared.insert(item.relative_path.clone()) {
            return Err(ArtifactError::Invalid);
        }
        let bytes = payloads
            .get(&item.relative_path)
            .ok_or(ArtifactError::Invalid)?;
        if bytes.len() as u64 != item.byte_length
            || format!("{:x}", Sha256::digest(bytes)) != item.sha256
        {
            return Err(ArtifactError::Invalid);
        }
    }
    Ok(manifest)
}

pub fn extract_verified_archive(
    path: &Path,
    expected: ArtifactKind,
    destination: &Path,
) -> Result<ArtifactManifestV1, ArtifactError> {
    let manifest = validate_archive(path, expected)?;
    std::fs::create_dir_all(destination).map_err(|_| ArtifactError::Io)?;
    let file = File::open(path).map_err(|_| ArtifactError::Io)?;
    let mut archive = ZipArchive::new(file).map_err(|_| ArtifactError::Invalid)?;
    for item in &manifest.entries {
        let mut source = archive
            .by_name(&item.relative_path)
            .map_err(|_| ArtifactError::Invalid)?;
        let target = destination.join(Path::new(&item.relative_path));
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|_| ArtifactError::Io)?;
        }
        let mut output = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(target)
            .map_err(|_| ArtifactError::Io)?;
        std::io::copy(&mut source, &mut output).map_err(|_| ArtifactError::Io)?;
        output.sync_all().map_err(|_| ArtifactError::Io)?;
    }
    Ok(manifest)
}

fn validate_payload_path(value: &str) -> Result<(), ArtifactError> {
    if value.contains('\\') || value.starts_with('/') || value.contains(':') {
        return Err(ArtifactError::Invalid);
    }
    let path = Path::new(value);
    if path
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(ArtifactError::Invalid);
    }
    if value == "database.sqlite3" {
        return Ok(());
    }
    let Some(file) = value.strip_prefix("attachments/") else {
        return Err(ArtifactError::Invalid);
    };
    if file.contains('/') || !file.ends_with(".webp") {
        return Err(ArtifactError::Invalid);
    }
    let stem = file.strip_suffix(".webp").ok_or(ArtifactError::Invalid)?;
    uuid::Uuid::parse_str(stem).map_err(|_| ArtifactError::Invalid)?;
    Ok(())
}

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactKind {
    Backup,
    PortableExport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupKind {
    Automatic,
    Manual,
    PreMigration,
    PreImport,
    PreRestore,
}

impl BackupKind {
    pub const fn file_token(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::Manual => "manual",
            Self::PreMigration => "pre-migration",
            Self::PreImport => "pre-import",
            Self::PreRestore => "pre-restore",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ManifestEntryV1 {
    pub relative_path: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ArtifactManifestV1 {
    pub format_version: u32,
    pub artifact_kind: ArtifactKind,
    pub app_version: String,
    pub database_schema_version: i64,
    pub created_at_ms: i64,
    pub backup_kind: Option<BackupKind>,
    pub entries: Vec<ManifestEntryV1>,
}

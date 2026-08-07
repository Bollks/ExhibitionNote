use serde::Serialize;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAttachmentRecord {
    pub id: Uuid,
    pub exhibition_id: Uuid,
    pub relative_path: String,
    pub width: u32,
    pub height: u32,
    pub file_size: u64,
    pub sha256: String,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExhibitionAttachmentDto {
    pub id: Uuid,
    pub exhibition_id: Uuid,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub file_size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredAttachment {
    pub dto: ExhibitionAttachmentDto,
    pub relative_path: String,
}

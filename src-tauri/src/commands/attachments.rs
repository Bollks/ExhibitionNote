use crate::db::exhibition_repository::{get_attachment, list_exhibition_attachments};
use crate::domain::attachment::ExhibitionAttachmentDto;
use crate::error::CommandErrorDto;
use crate::services::image_drafts::{DraftError, ImageDraftDto};
use crate::state::AppState;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use tauri::State;
use tauri::ipc::{InvokeBody, Request, Response};
use uuid::Uuid;

#[tauri::command(async)]
pub fn stage_source_image(
    request: Request<'_>,
    state: State<'_, AppState>,
) -> Result<ImageDraftDto, CommandErrorDto> {
    let mime = request
        .headers()
        .get("x-declared-mime")
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| map_draft_error(DraftError::InvalidMime))?
        .to_owned();
    let bytes = match request.body() {
        InvokeBody::Raw(bytes) => bytes.clone(),
        InvokeBody::Json(_) => return Err(map_draft_error(DraftError::InvalidBody)),
    };
    let services = tauri::async_runtime::block_on(state.ready())
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    services
        .image_drafts
        .stage(&mime, &bytes)
        .map_err(map_draft_error)
}

#[tauri::command]
pub async fn discard_source_image_draft(
    state: State<'_, AppState>,
    draft_id: Uuid,
) -> Result<(), CommandErrorDto> {
    let services = state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    services
        .image_drafts
        .discard(draft_id)
        .map_err(map_draft_error)
}

#[tauri::command]
pub async fn list_exhibition_source_images(
    state: State<'_, AppState>,
    exhibition_id: Uuid,
) -> Result<Vec<ExhibitionAttachmentDto>, CommandErrorDto> {
    let services = state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    list_exhibition_attachments(&services.database, exhibition_id)
        .await
        .map_err(|_| CommandErrorDto::persistence("attachment_read_failed"))
}

#[tauri::command]
pub async fn read_exhibition_attachment(
    state: State<'_, AppState>,
    attachment_id: Uuid,
) -> Result<Response, CommandErrorDto> {
    let services = state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    let stored = get_attachment(&services.database, attachment_id)
        .await
        .map_err(|_| {
            CommandErrorDto::business("attachment_not_found", "未找到这张原始图片。", false)
        })?;
    let relative = Path::new(&stored.relative_path);
    if relative.components().count() != 1
        || relative.extension().and_then(|value| value.to_str()) != Some("webp")
        || relative
            .file_stem()
            .and_then(|value| value.to_str())
            .and_then(|value| Uuid::parse_str(value).ok())
            != Some(attachment_id)
    {
        return Err(CommandErrorDto::persistence("attachment_path_invalid"));
    }
    let path = services.generation.attachments.join(relative);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|_| CommandErrorDto::persistence("attachment_read_failed"))?;
    if !metadata.is_file() || is_reparse_point(&metadata) {
        return Err(CommandErrorDto::persistence("attachment_path_invalid"));
    }
    let bytes =
        fs::read(path).map_err(|_| CommandErrorDto::persistence("attachment_read_failed"))?;
    if bytes.len() as u64 != stored.dto.file_size
        || format!("{:x}", Sha256::digest(&bytes)) != stored.dto.sha256
    {
        return Err(CommandErrorDto::persistence("attachment_integrity_failed"));
    }
    Ok(Response::new(bytes))
}

fn map_draft_error(error: DraftError) -> CommandErrorDto {
    match error {
        DraftError::InvalidMime => {
            CommandErrorDto::business("invalid_image_mime", "图片格式声明无效。", false)
        }
        DraftError::InvalidBody => {
            CommandErrorDto::business("raw_image_body_required", "图片必须以原始字节发送。", false)
        }
        DraftError::InvalidImage => {
            CommandErrorDto::business("invalid_image", "无法读取这张图片。", false)
        }
        DraftError::LimitExceeded => {
            CommandErrorDto::business("image_limit_exceeded", "图片尺寸或大小超出限制。", false)
        }
        DraftError::MissingOrUnavailable => CommandErrorDto::business(
            "image_draft_unavailable",
            "图片草稿不存在或正在使用。",
            false,
        ),
        DraftError::Persistence => CommandErrorDto::persistence("image_staging_failed"),
    }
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
